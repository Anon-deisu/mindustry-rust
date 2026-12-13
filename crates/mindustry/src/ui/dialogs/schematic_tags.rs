// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java (tag dialogs)
use super::{full_text_dialog::label_text, schematics_dialog::{SchematicCatalog, SchematicUi}};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
    },
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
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

#[derive(Clone)]
enum Page {
    All,
    Add(usize),
    New {
        schematic: Option<usize>,
        text: String,
    },
    Icons(Option<usize>),
    Rename {
        from: String,
        text: String,
    },
    Delete(String),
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
    Accept,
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
    Duplicate,
}

#[derive(Default)]
pub struct SchematicTags {
    page: Option<Page>,
    history: Vec<(Page, f32)>,
    scroll: f32,
    pressed: Option<Hit>,
    editor: Option<TextField>,
    field_style: TextFieldStyle,
    text_commands: Vec<TextFieldCommand>,
}

impl SchematicTags {
    pub(crate) fn base_dialog_visibility(&self) -> [bool; 2] {
        let contains = |test: fn(&Page) -> bool| {
            self.page.as_ref().is_some_and(test) || self.history.iter().any(|(page, _)| test(page))
        };
        [contains(|page| matches!(page, Page::All)),
            contains(|page| matches!(page, Page::Add(_)))]
    }

    pub(super) fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource, scale: f32) {
        self.field_style = TextFieldStyle::from_style(styles.get("defaultField"), assets, scale);
    }
    pub(super) fn take_text_commands(&mut self) -> Vec<TextFieldCommand> {
        std::mem::take(&mut self.text_commands)
    }
    pub(super) fn focused_text_field_id(&self) -> Option<u64> {
        self.editor.as_ref().filter(|field| field.focused()).map(TextField::instance_id)
    }
    pub(super) fn cancel_native_repeat(&mut self, field_id: u64) {
        if let Some(editor) = &mut self.editor {
            editor.cancel_native_repeat(field_id);
        }
    }
    fn prepare_editor(&mut self, ui: &SchematicUi, metrics: &impl TextMetrics) {
        let Some(Page::New { text, .. } | Page::Rename { text, .. }) = &self.page else {
            return;
        };
        let editor = self.editor.get_or_insert_with(|| {
            let mut field = TextField::new(text, metrics);
            // UI.showTextInput's default overload uses a 32-character field.
            field.max_length = 32;
            field.set_focused(true);
            field.set_cursor_position(text.encode_utf16().count());
            field
        });
        editor.scale = ui.scale;
        editor.style = self.field_style.clone();
        editor.set_bounds(Self::field(ui), metrics);
        editor.prepare(metrics);
    }
    fn input_editor(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> bool {
        let Some(editor) = &mut self.editor else { return false; };
        let response = editor.input(event, metrics);
        if response.changed {
            let Some(Page::New { text, .. } | Page::Rename { text, .. }) = &mut self.page else {
                unreachable!()
            };
            *text = editor.text().unwrap();
        }
        self.text_commands.extend(response.commands.into_iter().filter_map(|command| match command {
            TextFieldCommand::Typed(_) => None,
            TextFieldCommand::TraverseFocus { .. } => Some(TextFieldCommand::OnscreenKeyboard(false)),
            command => Some(command),
        }));
        response.handled
    }
    pub fn shown(&self) -> bool {
        self.page.is_some()
    }
    pub fn show_all(&mut self) {
        self.open(Page::All);
    }
    pub fn show_add(&mut self, index: usize) {
        self.open(Page::Add(index));
    }
    fn open(&mut self, page: Page) {
        self.history.clear();
        self.editor = None;
        self.page = Some(page);
        self.scroll = 0.0;
        self.pressed = None;
    }
    pub fn hide(&mut self) {
        self.page = None;
        self.editor = None;
        self.history.clear();
        self.pressed = None;
    }
    fn push(&mut self, page: Page) {
        self.editor = None;
        self.history.push((self.page.take().unwrap(), self.scroll));
        self.page = Some(page);
        self.scroll = 0.0;
    }
    fn back(&mut self) {
        let Some((page, scroll)) = self.history.pop() else {
            return self.hide();
        };
        self.editor = None;
        self.page = Some(page);
        self.scroll = scroll;
        self.pressed = None;
    }
    pub fn command_succeeded(&mut self, command: &SchematicTagCommand) {
        match command {
            SchematicTagCommand::Create {
                schematic: Some(_), ..
            } => self.hide(),
            SchematicTagCommand::Create { .. }
            | SchematicTagCommand::Rename { .. }
            | SchematicTagCommand::Delete(_) => self.back(),
            SchematicTagCommand::Move { .. } => {}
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
    fn field(ui: &SchematicUi) -> Bounds {
        let width = (400.0 * ui.scale).min(ui.width - 40.0 * ui.scale);
        Bounds::new(
            (ui.width - width) / 2.0,
            ui.height / 2.0,
            width,
            55.0 * ui.scale,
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
                .filter(|schematic| schematic.borrow().labels.borrow().contains(tag))
                .count();
            let count = bundle.format("schematic.tagged", &[&count.to_string()]);
            let width = (metrics
                .width(label_text(tag, bundle), FontKind::Default, ui.scale)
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
        &mut self,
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
        let editing = matches!(
            page,
            Page::New { .. } | Page::Rename { .. } | Page::Delete(_)
        );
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
            ui.footer(0, if editing { 2 } else { 1 }),
            Hit::Back,
            bundle
                .resolve(if editing { "@cancel" } else { "@back" })
                .into(),
            Some("left"),
            true,
            String::new(),
        );
        let mut height = 0.0;
        let create_row_height = 50.0 * s;
        match page {
            Page::All => {
                // showAllTags rebuilds the same ScrollPane after a rename or deletion.
                let cards = Self::cards(catalog, ui, metrics, bundle, 0.0);
                if let Some(card) = cards.last() {
                    height = pane.y + pane.height - card.y;
                }
                self.scroll = self.scroll.min((height + create_row_height - pane.height).max(0.0));
                for (index, (tag, card)) in catalog.tags.iter().zip(&cards).enumerate() {
                    let x = card.x;
                    let y = card.y + self.scroll;
                    let card_width = card.width;
                    let count = catalog
                        .schematics
                        .iter()
                        .filter(|schematic| schematic.borrow().labels.borrow().contains(tag))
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
                    // SchematicsDialog.showAllTags binds the click to the count label.
                    let count = bundle.format("schematic.tagged", &[&count.to_string()]);
                    let line = metrics.line_height(FontKind::Default, s);
                    add(
                        Bounds::new(
                            x + 46.0 * s, y + 29.0 * s - line / 2.0,
                            metrics.width(&count, FontKind::Default, s).min(card_width - 94.0 * s),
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
            }
            Page::Add(index) => {
                let schematic = catalog.schematics[*index].borrow();
                let mut x = pane.x;
                let mut row = 0;
                for tag in catalog
                    .tags
                    .iter()
                    .filter(|tag| !schematic.labels.borrow().contains(tag))
                {
                    let label = label_text(tag, bundle);
                    let width =
                        (metrics.width(label, FontKind::Default, s) + 32.0 * s).min(pane.width);
                    if x > pane.x && x + width > pane.x + pane.width {
                        x = pane.x;
                        row += 1;
                    }
                    add(
                        Bounds::new(
                            x,
                            pane.y + pane.height + self.scroll - (row + 1) as f32 * 46.0 * s,
                            width,
                            42.0 * s,
                        ),
                        Hit::Add(tag.clone(), *index),
                        label.into(),
                        None,
                        true,
                        String::new(),
                    );
                    x += width + 4.0 * s;
                }
                height = (row + 1) as f32 * 46.0 * s;
            }
            Page::Icons(schematic) => {
                let cols = ((pane.width / (52.0 * s)) as usize).clamp(1, 20);
                let mut index = 0;
                for name in ACCESSIBLE_ICONS {
                    let tag = icon_code(name).unwrap().to_string();
                    if catalog.tags.contains(&tag) {
                        continue;
                    }
                    add(
                        Bounds::new(
                            pane.x + (index % cols) as f32 * 52.0 * s,
                            pane.y + pane.height + self.scroll
                                - (index / cols + 1) as f32 * 52.0 * s,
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
                // Each content family starts on a new row, like the source's accent separators.
                let mut group = None;
                for icon in catalog
                    .icons
                    .iter()
                    .filter(|icon| !catalog.tags.contains(&icon.tag))
                {
                    if group != Some(icon.group) {
                        index = index.div_ceil(cols) * cols;
                        group = Some(icon.group);
                    }
                    let bounds = Bounds::new(
                        pane.x + (index % cols) as f32 * 52.0 * s,
                        pane.y + pane.height + self.scroll - (index / cols + 1) as f32 * 52.0 * s,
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
                height = index.div_ceil(cols) as f32 * 52.0 * s;
            }
            Page::New { text, .. } | Page::Rename { text, .. } => {
                add(
                    ui.footer(1, 2),
                    Hit::Accept,
                    bundle.resolve("@ok").into(),
                    Some("ok"),
                    !text.is_empty(),
                    String::new(),
                );
            }
            Page::Delete(_) => {
                add(
                    ui.footer(1, 2),
                    Hit::Accept,
                    bundle.resolve("@ok").into(),
                    Some("ok"),
                    true,
                    String::new(),
                );
            }
        }
        if let Page::All | Page::Add(_) = page {
            let schematic = match page {
                Page::Add(index) => Some(*index),
                _ => None,
            };
            let y = pane.y + pane.height + self.scroll - height - create_row_height;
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
            height += create_row_height;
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
        &mut self,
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
                    && (matches!(control.hit, Hit::Back | Hit::Accept)
                        || pane.contains(ui.pointer[0], ui.pointer[1]))
            })
            .map(|control| control.hit)
    }
    fn accept(&mut self, catalog: &SchematicCatalog<'_>) -> Option<TagAction> {
        let action = match self.page.as_ref()? {
            Page::New { schematic, text } if !text.is_empty() => {
                Some(if catalog.tags.contains(text) {
                    TagAction::Duplicate
                } else {
                    TagAction::Command(SchematicTagCommand::Create {
                        tag: text.clone(),
                        schematic: *schematic,
                    })
                })
            }
            Page::Rename { from, text } if !text.is_empty() && from != text => {
                Some(if catalog.tags.contains(text) {
                    TagAction::Duplicate
                } else {
                    TagAction::Command(SchematicTagCommand::Rename {
                        from: from.clone(),
                        to: text.clone(),
                    })
                })
            }
            Page::Delete(tag) => Some(TagAction::Command(SchematicTagCommand::Delete(tag.clone()))),
            _ => None,
        };
        if matches!(action, Some(TagAction::Duplicate)) {
            // UI.showTextInput closes after the callback even when the tag already exists.
            self.back();
        }
        action
    }
    pub(super) fn input(
        &mut self,
        event: UiInput,
        catalog: &SchematicCatalog<'_>,
        ui: &SchematicUi,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
    ) -> Option<TagAction> {
        self.prepare_editor(ui, metrics);
        if !matches!(event, UiInput::KeyEscape | UiInput::KeyEnter
            | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }))
            && self.input_editor(&event, metrics)
        {
            return None;
        }
        match event {
            UiInput::KeyEscape => self.back(),
            UiInput::KeyEnter | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }) => {
                if matches!(&self.page, Some(Page::Rename { from, text }) if from == text) {
                    self.back();
                } else {
                    return self.accept(catalog);
                }
            }
            UiInput::Scroll { amount } => {
                let height = self.controls(catalog, ui, metrics, bundle).1;
                self.scroll = (self.scroll + amount * 40.0 * ui.scale)
                    .clamp(0.0, (height - Self::pane(ui).height).max(0.0));
            }
            UiInput::PointerDown => self.pressed = self.hit(catalog, ui, metrics, bundle),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(catalog, ui, metrics, bundle) {
                    match pressed {
                        Some(Hit::Back) => self.back(),
                        Some(Hit::New(schematic)) => self.push(Page::New {
                            schematic,
                            text: String::new(),
                        }),
                        Some(Hit::Icons(schematic)) => self.push(Page::Icons(schematic)),
                        Some(Hit::Rename(tag)) => self.push(Page::Rename {
                            from: tag.clone(),
                            text: tag,
                        }),
                        Some(Hit::Delete(tag)) => self.push(Page::Delete(tag)),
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
                        Some(Hit::Accept) => {
                            if matches!(&self.page, Some(Page::Rename { from, text }) if from == text)
                            {
                                self.back();
                            } else {
                                return self.accept(catalog);
                            }
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
        self.prepare_editor(ui, metrics);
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
    ) {
        self.prepare_editor(ui, metrics);
        let (controls, _) = self.controls(catalog, ui, metrics, bundle);
        let Some(page) = &self.page else {
            return;
        };
        let title = match page {
            Page::All => "@schematic.edittags",
            Page::Add(_) | Page::New { .. } | Page::Icons(_) => "@schematic.addtag",
            Page::Rename { .. } => "@schematic.renametag",
            Page::Delete(_) => "@confirm",
        };
        ui.frame(list, bundle.resolve(title), styles);
        let pane = Self::pane(ui);
        list.push_clip(pane.rect());
        if matches!(page, Page::All) {
            list.color = Pal::GRAY;
            for card in Self::cards(catalog, ui, metrics, bundle, self.scroll) {
                list.rect(card.x, card.y, card.width, card.height);
            }
        }
        for control in controls
            .iter()
            .filter(|control| !matches!(control.hit, Hit::Back | Hit::Accept))
        {
            if matches!(control.hit, Hit::Move(..) | Hit::Rename(_) | Hit::Delete(_)) {
                list.color = if !control.enabled {
                    Color::DARK_GRAY
                } else if control.bounds.contains(ui.pointer[0], ui.pointer[1]) {
                    Pal::ACCENT
                } else {
                    WHITE
                };
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(control.icon.unwrap()).unwrap(),
                    [
                        control.bounds.x + control.bounds.width / 2.0,
                        control.bounds.y + control.bounds.height / 2.0,
                    ],
                );
            } else if let Hit::Filter(tag) = &control.hit {
                let count_y = control.bounds.y + control.bounds.height / 2.0;
                list.color = WHITE;
                list.text(
                    label_text(tag, bundle),
                    [control.bounds.x, count_y + 30.0 * ui.scale],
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
                    control.label.as_str(),
                    [control.bounds.x, count_y],
                    ui.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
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
        for control in controls
            .iter()
            .filter(|control| matches!(control.hit, Hit::Back | Hit::Accept))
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
        match page {
            Page::New { .. } | Page::Rename { .. } => {
                self.editor.as_mut().unwrap().draw(list, metrics, 1.0);
            }
            Page::Delete(tag) => {
                list.color = Color::LIGHT_GRAY;
                list.text_wrapped(
                    bundle.resolve("@schematic.tagdelconfirm"),
                    [ui.width / 2.0, ui.height / 2.0 + 55.0 * ui.scale],
                    pane.width,
                    ui.scale,
                    align::CENTER,
                    FontKind::Default,
                );
                list.color = Pal::ACCENT;
                list.text(
                    tag,
                    [ui.width / 2.0, ui.height / 2.0],
                    ui.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            _ => {}
        }
        if let Some(control) = controls.iter().find(|control| {
            !control.tooltip.is_empty()
                && control.bounds.contains(ui.pointer[0], ui.pointer[1])
                && pane.contains(ui.pointer[0], ui.pointer[1])
        }) {
            ui.tooltip(list, &control.tooltip, metrics);
        }
    }
}
