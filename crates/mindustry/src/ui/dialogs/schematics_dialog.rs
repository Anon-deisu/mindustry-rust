// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java
use super::{
    network_widgets::DialogTooltips,
    schematic_preview::SchematicImage,
    schematic_tags::{SchematicIconTag, SchematicTagCommand, SchematicTags, TagAction},
};
use crate::{
    arc::{
        graphics::Color,
        math::Mathf,
        scene::ui::{
            scroll_pane::ScrollPane,
            text_area::TextArea,
            text_field::{
                TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle,
            },
            tooltip::TooltipTarget,
        },
        util::strings::auto_fixed,
    },
    ctype::ContentRef,
    game::{Schematic, SchematicHandle},
    graphics::{
        Layer, Pal,
        draw::{DrawList, FontKind, align},
        schematic_renderer::SchematicRenderer,
    },
    type_::{Item, ItemSeq},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, ellipsis},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
        menus::{MenuCommand, Menus},
    },
    world::BlockStore,
};
use std::io;

/// No filesystem, clipboard or build state is owned by the dialog. Indices name
/// entries in the borrowed canonical library for the duration of one command.
#[derive(Clone, Debug, PartialEq)]
pub enum SchematicCommand {
    Use(usize),
    ImportClipboard,
    ImportFiles,
    ExportClipboard(usize),
    ExportFile(usize),
    SaveMetadata {
        index: usize,
        name: String,
        description: String,
    },
    Delete(usize),
    SetLabel {
        index: usize,
        tag: String,
        present: bool,
    },
    Tags(SchematicTagCommand),
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    OpenWorkshop,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    ViewListing(usize),
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    Publish(usize),
    Info(String),
    Hidden,
}

/// `icons` contains the platform's actual unlocked, visible content emojis in
/// Vars.defaultContentIcons order. It does not contain a second content registry.
pub struct SchematicCatalog<'a> {
    pub schematics: &'a [SchematicHandle],
    pub tags: &'a [String],
    pub icons: &'a [SchematicIconTag],
}

#[derive(Clone, Copy)]
pub struct SchematicContext {
    pub menu: bool,
    pub schematics_allowed: bool,
    pub clipboard_available: bool,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub workshop: bool,
}

pub struct SchematicDetails<'a> {
    pub blocks: &'a BlockStore,
    pub items: &'a [Item],
    pub core_items: Option<&'a ItemSeq>,
    pub infinite_resources: bool,
    /// PowerGenerator.getDisplayedPowerProduction; non-generators return zero.
    pub power_production: &'a dyn Fn(&ContentRef) -> f32,
}

enum Screen {
    Library,
    Info(usize),
    Import,
    Export(usize),
    Edit {
        index: usize,
        name: TextField,
        description: TextArea,
    },
}

struct ParentDialog {
    screen: Screen,
    panes: SchematicPanes,
}

#[derive(Default)]
struct SchematicPanes {
    vertical: ScrollPane,
    labels: ScrollPane,
    top: f32,
    left: f32,
    label_pref: f32,
}

impl SchematicPanes {
    fn layout(&mut self, pane: Bounds, height: f32, centered: bool) {
        self.vertical.set_scrolling_disabled(true, false);
        let content = self.vertical.layout(pane, [0.0, height]);
        self.top = content.y + content.height;
        if centered {
            self.top -= (content.height - height) / 2.0;
        }
    }
    fn layout_labels(&mut self, bounds: Bounds, width: f32) {
        self.labels.set_scrolling_disabled(false, true);
        self.left = self.labels.layout(bounds, [width, 0.0]).x;
    }
    fn over_labels(&self, [x, y]: [f32; 2]) -> bool {
        self.labels.area.contains(x, y) && self.labels.max_x() > 0.0
    }
    fn press(&mut self, point: [f32; 2]) -> bool {
        if self.over_labels(point) {
            self.labels.press(point, true)
        } else {
            self.vertical.press(point, true)
        }
    }
    fn drag(&mut self, point: [f32; 2]) -> bool {
        self.vertical.drag(point) | self.labels.drag(point)
    }
    fn release(&mut self, point: [f32; 2]) -> bool {
        self.vertical.release(point) | self.labels.release(point)
    }
}

#[derive(Clone, PartialEq)]
enum Hit {
    Back,
    Import,
    EditTags,
    Filter(String),
    Select(usize),
    Info(usize),
    Export(usize),
    Edit(usize),
    Delete(usize),
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    ViewListing(usize),
    AddLabel(usize),
    RemoveLabel(usize, String),
    ImportClipboard,
    ImportFiles,
    ExportClipboard(usize),
    ExportFile(usize),
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    Publish(usize),
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    OpenWorkshop,
    Accept,
}

struct Control {
    bounds: Bounds,
    hit: Hit,
    label: String,
    icon: Option<&'static str>,
    tooltip: String,
    enabled: bool,
    checked: bool,
    clipped: bool,
}

pub(super) struct SchematicUi {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub pointer: [f32; 2],
    pub button_padding: [f32; 4],
    pub button_min_width: f32,
}

impl SchematicUi {
    pub fn tag_width(&self, text: &str, metrics: &impl TextMetrics, removable: bool) -> f32 {
        // Tex.button margins, then padRight(4) and a 42px cancel cell with -9 on both sides.
        let cancel = if removable { 28.0 * self.scale } else { 0.0 };
        (metrics.width(text, FontKind::Default, self.scale)
            + self.button_padding[0]
            + self.button_padding[1]
            + cancel)
            .max(self.button_min_width)
    }
    fn remove_label_button(&self, bounds: Bounds) -> Bounds {
        Bounds::new(
            bounds.x + bounds.width - self.button_padding[1] - 33.0 * self.scale,
            bounds.y,
            42.0 * self.scale,
            bounds.height,
        )
    }
    pub fn footer(&self, index: usize, count: usize) -> Bounds {
        let width = (if self.height > self.width {
            150.0
        } else {
            210.0
        } * self.scale)
            .min((self.width - 16.0 * self.scale) / count as f32);
        Bounds::new(
            (self.width - count as f32 * width) / 2.0 + index as f32 * width,
            8.0 * self.scale,
            width - 4.0 * self.scale,
            64.0 * self.scale,
        )
    }
    pub fn frame(&self, list: &mut DrawList, title: &str, styles: &Styles) {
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
        styles
            .get("defaultDialog")
            .drawable("background")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.width, self.height),
                self.scale,
                1.0,
            );
        if title.is_empty() {
            return;
        }
        list.color = Pal::ACCENT;
        list.text(
            title,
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
    }
    pub fn button(
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        label: &str,
        icon: Option<&str>,
        enabled: bool,
        checked: bool,
        styles: &Styles,
    ) {
        let over = bounds.contains(self.pointer[0], self.pointer[1]);
        if enabled {
            list.cursor_hit(bounds.rect(), crate::ui::fonts::Cursor::Hand);
        }
        let style = styles.get(if checked { "togglet" } else { "defaultt" });
        style
            .drawable(if !enabled {
                "disabled"
            } else if checked {
                "checked"
            } else if over {
                "over"
            } else {
                "up"
            })
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        list.color = if enabled { WHITE } else { Color::GRAY };
        if let Some(icon) = icon {
            crate::ui::icon_draw::centered_font(
                list,
                icon_code(icon).unwrap(),
                crate::ui::fonts::icon_font(icon),
                [
                    if label.is_empty() {
                        bounds.x + bounds.width / 2.0
                    } else {
                        bounds.x + 26.0 * self.scale
                    },
                    bounds.y + bounds.height / 2.0,
                ],
            );
        }
        if !label.is_empty() {
            list.push_clip(bounds.rect());
            list.text(
                label,
                [
                    bounds.x
                        + bounds.width / 2.0
                        + if icon.is_some() {
                            14.0 * self.scale
                        } else {
                            0.0
                        },
                    bounds.y + bounds.height / 2.0,
                ],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.pop_clip();
        }
    }
}

pub struct SchematicsDialog {
    pub shown: bool,
    pub should_pause: bool,
    pub mobile: bool,
    pub tags: SchematicTags,
    ui: SchematicUi,
    screen: Screen,
    history: Vec<ParentDialog>,
    search_field: TextField,
    search: String,
    selected_tags: Vec<String>,
    panes: SchematicPanes,
    rebuild_labels: bool,
    tooltips: DialogTooltips,
    tooltip_targets: Vec<TooltipTarget>,
    pressed: Option<Hit>,
}

impl Default for SchematicsDialog {
    fn default() -> Self {
        Self {
            shown: false,
            should_pause: true,
            mobile: false,
            tags: SchematicTags::default(),
            ui: SchematicUi {
                width: 0.0,
                height: 0.0,
                scale: 1.0,
                pointer: [0.0, 0.0],
                button_padding: [0.0; 4],
                button_min_width: 0.0,
            },
            screen: Screen::Library,
            history: Vec::new(),
            search_field: TextField::default(),
            search: String::new(),
            selected_tags: Vec::new(),
            panes: SchematicPanes::default(),
            rebuild_labels: false,
            tooltips: DialogTooltips::default(),
            tooltip_targets: Vec::new(),
            pressed: None,
        }
    }
}

impl SchematicsDialog {
    pub(crate) fn dialog_depth(&self) -> usize {
        if !self.shown {
            return 0;
        }
        self.history.len() + 1
    }

    pub fn tooltip_targets(&self) -> &[TooltipTarget] {
        &self.tooltip_targets
    }
    pub fn importing(&self) -> bool {
        self.shown && matches!(self.screen, Screen::Import)
    }
    pub fn act(&mut self, delta: f32) {
        self.panes.vertical.act(delta);
        self.panes.labels.act(delta);
    }
    pub fn scroll_horizontal(&mut self, amount: f32) {
        if !self.tags.shown() && self.panes.over_labels(self.ui.pointer) {
            self.panes.labels.wheel(amount, 0.0);
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.ui.width = width;
        self.ui.height = height;
        self.ui.scale = scale;
        if matches!(self.screen, Screen::Library) {
            self.panes = SchematicPanes::default();
        }
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.should_pause = true;
        self.screen = Screen::Library;
        self.history.clear();
        self.tags.hide();
        self.search.clear();
        self.search_field = TextField::default();
        self.search_field.set_focused(!self.mobile);
        self.panes = SchematicPanes::default();
        self.tooltip_targets.clear();
        self.pressed = None;
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.tags.hide();
        self.pressed = None;
        self.search_field.set_focused(false);
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.tags.shown() {
            return None;
        }
        match &self.screen {
            Screen::Library if self.search_field.focused() => Some(self.search_field.instance_id()),
            Screen::Edit {
                name, description, ..
            } => {
                if name.focused() {
                    Some(name.instance_id())
                } else {
                    description.focused().then(|| description.instance_id())
                }
            }
            _ => None,
        }
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.search_field.cancel_native_repeat(field_id);
        if let Screen::Edit {
            name, description, ..
        } = &mut self.screen
        {
            name.cancel_native_repeat(field_id);
            description.cancel_native_repeat(field_id);
        }
    }
    pub fn search_shortcut(
        &self,
        focused: Option<u64>,
        schematics: &[SchematicHandle],
        allowed: bool,
    ) -> Option<SchematicCommand> {
        if focused != Some(self.search_field.instance_id())
            || self.search_field.composition.is_some()
        {
            return None;
        }
        self.visible_indices(schematics)
            .first()
            .map(|&index| Self::use_schematic(index, allowed))
    }
    pub fn search(&self) -> &str {
        &self.search
    }
    pub fn selected_tags(&self) -> &[String] {
        &self.selected_tags
    }
    fn clear_search(&mut self, metrics: &impl TextMetrics) {
        if !self.search.is_empty()
            && matches!(self.screen, Screen::Library)
            && self
                .search_bounds()
                .contains(self.ui.pointer[0], self.ui.pointer[1])
        {
            self.search_field.set_text("", metrics);
            self.search.clear();
            self.panes.vertical = ScrollPane::default();
        }
    }
    pub fn show_info(&mut self, index: usize) {
        self.rebuild_labels = true;
        if !self.shown {
            // InputHandler.showSchematicSave opens the information dialog
            // directly over the game; there is no hidden library below it.
            self.shown = true;
            self.should_pause = false;
            self.history.clear();
            self.screen = Screen::Info(index);
            self.panes = SchematicPanes::default();
            self.tooltip_targets.clear();
        } else {
            self.push(Screen::Info(index));
        }
    }
    pub fn show_import(&mut self) {
        if !self.shown {
            self.show();
        }
        self.push(Screen::Import);
    }
    pub fn show_export(&mut self, index: usize) {
        if !self.shown {
            self.show();
        }
        self.push(Screen::Export(index));
    }
    pub fn show_edit(&mut self, index: usize, schematic: &Schematic, metrics: &impl TextMetrics) {
        if !self.shown {
            self.show();
        }
        self.rebuild_labels = true;
        self.push(Screen::Edit {
            index,
            name: TextField::new(schematic.name(), metrics),
            description: TextArea::new(schematic.description(), metrics),
        });
    }
    pub fn import_files_selected(&mut self) {
        if matches!(self.screen, Screen::Import) {
            drop(self.back());
        }
    }
    pub fn metadata_saved(&mut self, index: usize) {
        // Schematics.saveChanges re-sorts the library before the nested
        // editor closes. Keep the parent bound to the same Schematic.
        if let Some(ParentDialog {
            screen: Screen::Info(parent),
            ..
        }) = self.history.last_mut()
        {
            *parent = index;
        }
        drop(self.back());
    }
    /// Call only after the platform command completed, including its disk write.
    pub fn command_succeeded(&mut self, command: &SchematicCommand) {
        match command {
            SchematicCommand::Use(_) => self.hide(),
            SchematicCommand::SetLabel { .. } => {
                self.rebuild_labels = true;
                self.tags.hide();
            }
            SchematicCommand::Tags(command) => {
                if matches!(
                    command,
                    SchematicTagCommand::Create {
                        schematic: Some(_),
                        ..
                    }
                ) {
                    self.rebuild_labels = true;
                }
                if let SchematicTagCommand::Rename { from, to } = command {
                    for tag in &mut self.selected_tags {
                        if tag == from {
                            *tag = to.clone();
                        }
                    }
                }
                if let SchematicTagCommand::Delete(tag) = command {
                    self.selected_tags.retain(|selected| selected != tag);
                }
                self.tags.command_succeeded(command);
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            SchematicCommand::OpenWorkshop | SchematicCommand::Publish(_) => {
                drop(self.back());
            }
            _ => {}
        }
    }
    pub fn visible_indices(&self, schematics: &[SchematicHandle]) -> Vec<usize> {
        let search = normalize(&self.search);
        schematics
            .iter()
            .enumerate()
            .filter_map(|(index, schematic)| {
                let schematic = schematic.borrow();
                (self
                    .selected_tags
                    .iter()
                    .all(|tag| schematic.labels.contains(tag))
                    && (self.search.is_empty() || normalize(schematic.name()).contains(&search)))
                .then_some(index)
            })
            .collect()
    }
    fn push(&mut self, screen: Screen) {
        self.history.push(ParentDialog {
            screen: std::mem::replace(&mut self.screen, screen),
            panes: std::mem::take(&mut self.panes),
        });
        self.tooltip_targets.clear();
        self.pressed = None;
    }
    fn back(&mut self) -> Option<SchematicCommand> {
        if let Some(parent) = self.history.pop() {
            self.screen = parent.screen;
            self.panes = parent.panes;
            self.tooltip_targets.clear();
            None
        } else {
            self.hide();
            Some(SchematicCommand::Hidden)
        }
    }
    fn columns(&self) -> usize {
        ((self.ui.width / (230.0 * self.ui.scale)) as usize).max(1)
    }
    fn pane(&self) -> Bounds {
        // makeButtonOverlay stacks the library footer in front of the pane.
        let (top, bottom) = if matches!(self.screen, Screen::Library) {
            (164.0, 0.0)
        } else {
            (66.0, 84.0)
        };
        Bounds::new(
            16.0 * self.ui.scale,
            bottom * self.ui.scale,
            self.ui.width - 32.0 * self.ui.scale,
            self.ui.height - (top + bottom) * self.ui.scale,
        )
    }
    fn search_bounds(&self) -> Bounds {
        Bounds::new(
            52.0 * self.ui.scale,
            self.ui.height - 110.0 * self.ui.scale,
            self.ui.width - 72.0 * self.ui.scale,
            48.0 * self.ui.scale,
        )
    }
    fn tag_bounds(&self, metrics: &impl TextMetrics, bundle: &Bundle) -> Bounds {
        let label = metrics.width(
            bundle.resolve("@schematic.tags"),
            FontKind::Default,
            self.ui.scale,
        );
        Bounds::new(
            24.0 * self.ui.scale + label,
            self.ui.height - 158.0 * self.ui.scale,
            self.ui.width - label - 96.0 * self.ui.scale,
            42.0 * self.ui.scale,
        )
    }
    fn card(&self, position: usize) -> Bounds {
        let s = self.ui.scale;
        let cols = self.columns();
        let pane = self.panes.vertical.area;
        Bounds::new(
            pane.x
                + (pane.width - cols as f32 * 208.0 * s) / 2.0
                + ((position % cols) as f32 * 208.0 + 4.0) * s,
            self.panes.top - ((position / cols + 1) as f32 * 258.0 - 4.0) * s,
            200.0 * s,
            250.0 * s,
        )
    }
    fn edit_field(&self, description: bool) -> Bounds {
        let s = self.ui.scale;
        let width = (400.0 * s).min(self.ui.width - 150.0 * s);
        Bounds::new(
            self.ui.width / 2.0 - width / 2.0 + 38.0 * s,
            self.ui.height / 2.0 + if description { -130.0 * s } else { 20.0 * s },
            width,
            if description { 140.0 * s } else { 55.0 * s },
        )
    }
    fn label_bounds(&self, metrics: &impl TextMetrics, bundle: &Bundle) -> Bounds {
        let s = self.ui.scale;
        if matches!(self.screen, Screen::Edit { .. }) {
            let field = self.edit_field(false);
            let width = (self.panes.label_pref + 42.0 * s).min(field.width);
            Bounds::new(
                field.x + (field.width - width) / 2.0,
                field.y + 65.0 * s,
                width,
                42.0 * s,
            )
        } else {
            let pane = self.panes.vertical.area;
            let label =
                metrics.width(bundle.resolve("@schematic.tags"), FontKind::Default, s) + 4.0 * s;
            let width = (self.panes.label_pref + 42.0 * s + label).min(pane.width - 12.0 * s);
            Bounds::new(
                pane.x + (pane.width - width) / 2.0 + label,
                self.panes.top - metrics.line_height(FontKind::Default, s) - 48.0 * s,
                width - label,
                42.0 * s,
            )
        }
    }
    fn controls(
        &self,
        catalog: &SchematicCatalog<'_>,
        context: SchematicContext,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
    ) -> Vec<Control> {
        let mut controls = Vec::new();
        let s = self.ui.scale;
        let mut add =
            |bounds, hit, label: String, icon, tooltip: String, enabled, checked, clipped| {
                controls.push(Control {
                    bounds,
                    hit,
                    label,
                    icon,
                    tooltip,
                    enabled,
                    checked,
                    clipped,
                });
            };
        match &self.screen {
            Screen::Library => {
                add(
                    self.ui.footer(0, 2),
                    Hit::Back,
                    bundle.resolve("@back").into(),
                    Some("left"),
                    String::new(),
                    true,
                    false,
                    false,
                );
                add(
                    self.ui.footer(1, 2),
                    Hit::Import,
                    bundle.resolve("@schematic.import").into(),
                    Some("download"),
                    String::new(),
                    true,
                    false,
                    false,
                );
                add(
                    Bounds::new(
                        self.ui.width - 64.0 * s,
                        self.ui.height - 158.0 * s,
                        42.0 * s,
                        42.0 * s,
                    ),
                    Hit::EditTags,
                    String::new(),
                    Some("pencilSmall"),
                    bundle.resolve("@schematic.edittags").into(),
                    true,
                    false,
                    false,
                );
                let pane = self.tag_bounds(metrics, bundle);
                let mut x = self.panes.left + 2.0 * s;
                for tag in catalog.tags {
                    let width = self.ui.tag_width(tag, metrics, false);
                    add(
                        Bounds::new(x, pane.y, width, 42.0 * s),
                        Hit::Filter(tag.clone()),
                        tag.clone(),
                        None,
                        String::new(),
                        true,
                        self.selected_tags.contains(tag),
                        true,
                    );
                    x += width + 4.0 * s;
                }
                for (position, index) in self
                    .visible_indices(catalog.schematics)
                    .into_iter()
                    .enumerate()
                {
                    let card = self.card(position);
                    let remove = (Hit::Delete(index), "trash", "@save.delete");
                    #[cfg(not(any(target_os = "android", target_os = "ios")))]
                    let remove = if context.workshop
                        && catalog.schematics[index].borrow().steam_id().is_some()
                    {
                        (Hit::ViewListing(index), "link", "@view.workshop")
                    } else {
                        remove
                    };
                    for (button, (hit, icon, tooltip)) in [
                        (Hit::Info(index), "info", "@info.title"),
                        (Hit::Export(index), "upload", "@editor.export"),
                        (Hit::Edit(index), "pencil", "@schematic.edit"),
                        remove,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        add(
                            Bounds::new(
                                card.x + button as f32 * 50.0 * s,
                                card.y + 200.0 * s,
                                50.0 * s,
                                50.0 * s,
                            ),
                            hit,
                            String::new(),
                            Some(icon),
                            bundle.resolve(tooltip).into(),
                            true,
                            false,
                            true,
                        );
                    }
                    add(
                        Bounds::new(card.x, card.y, card.width, 200.0 * s),
                        Hit::Select(index),
                        String::new(),
                        None,
                        String::new(),
                        true,
                        false,
                        true,
                    );
                }
            }
            Screen::Info(index) => {
                for (i, (hit, label, icon)) in [
                    (Hit::Back, "@back", "left"),
                    (Hit::Export(*index), "@editor.export", "upload"),
                    (Hit::Edit(*index), "@edit", "edit"),
                ]
                .into_iter()
                .enumerate()
                {
                    add(
                        self.ui.footer(i, 3),
                        hit,
                        bundle.resolve(label).into(),
                        Some(icon),
                        String::new(),
                        true,
                        false,
                        false,
                    );
                }
            }
            Screen::Edit { name, .. } => {
                add(
                    self.ui.footer(0, 2),
                    Hit::Accept,
                    bundle.resolve("@ok").into(),
                    Some("ok"),
                    String::new(),
                    !name.text_utf16().is_empty(),
                    false,
                    false,
                );
                add(
                    self.ui.footer(1, 2),
                    Hit::Back,
                    bundle.resolve("@cancel").into(),
                    Some("cancel"),
                    String::new(),
                    true,
                    false,
                    false,
                );
            }
            Screen::Import | Screen::Export(_) => {
                add(
                    self.ui.footer(0, 1),
                    Hit::Back,
                    bundle.resolve("@back").into(),
                    Some("left"),
                    String::new(),
                    true,
                    false,
                    false,
                );
                let buttons: Vec<(Hit, &str, &str, bool)> = match &self.screen {
                    Screen::Import => {
                        let mut buttons = vec![
                            (
                                Hit::ImportClipboard,
                                "@load.clipboard",
                                "copy",
                                context.clipboard_available,
                            ),
                            (Hit::ImportFiles, "@import.file", "download", true),
                        ];
                        #[cfg(not(any(target_os = "android", target_os = "ios")))]
                        if context.workshop {
                            buttons.push((Hit::OpenWorkshop, "@workshop.browse", "book", true));
                        }
                        buttons
                    }
                    Screen::Export(index) => {
                        let mut buttons = Vec::new();
                        #[cfg(not(any(target_os = "android", target_os = "ios")))]
                        if context.workshop
                            && catalog.schematics[*index].borrow().steam_id().is_none()
                        {
                            buttons.push((Hit::Publish(*index), "@workshop.share", "book", true));
                        }
                        buttons.push((
                            Hit::ExportClipboard(*index),
                            "@copy.clipboard",
                            "copy",
                            true,
                        ));
                        buttons.push((Hit::ExportFile(*index), "@export.file", "export", true));
                        buttons
                    }
                    _ => unreachable!(),
                };
                let height = buttons.len() as f32 * 60.0 * s;
                for (row, (hit, label, icon, enabled)) in buttons.into_iter().enumerate() {
                    add(
                        Bounds::new(
                            self.ui.width / 2.0 - 140.0 * s,
                            self.ui.height / 2.0 + height / 2.0 - (row + 1) as f32 * 60.0 * s,
                            280.0 * s,
                            60.0 * s,
                        ),
                        hit,
                        bundle.resolve(label).into(),
                        Some(icon),
                        String::new(),
                        enabled,
                        false,
                        false,
                    );
                }
            }
        }
        if let Screen::Info(index) | Screen::Edit { index, .. } = &self.screen {
            let pane = self.label_bounds(metrics, bundle);
            let schematic = catalog.schematics[*index].borrow();
            let mut x = self.panes.left + 3.0 * s;
            for tag in &schematic.labels {
                let width = self.ui.tag_width(tag, metrics, true);
                add(
                    Bounds::new(x, pane.y, width, 42.0 * s),
                    Hit::RemoveLabel(*index, tag.clone()),
                    tag.clone(),
                    Some("cancelSmall"),
                    String::new(),
                    true,
                    false,
                    true,
                );
                x += width + 6.0 * s;
            }
            add(
                Bounds::new(pane.x + pane.width - 42.0 * s, pane.y, 42.0 * s, 42.0 * s),
                Hit::AddLabel(*index),
                String::new(),
                Some("addSmall"),
                bundle.resolve("@schematic.addtag").into(),
                true,
                false,
                matches!(self.screen, Screen::Info(_)),
            );
        }
        controls
    }
    fn control_clip(
        &self,
        control: &Control,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
    ) -> Bounds {
        match &control.hit {
            Hit::Filter(_) => self.tag_bounds(metrics, bundle),
            Hit::RemoveLabel(..) => {
                let mut pane = self.label_bounds(metrics, bundle);
                pane.width -= 42.0 * self.ui.scale;
                if matches!(self.screen, Screen::Info(_)) {
                    pane = intersection(pane, self.panes.vertical.area);
                }
                pane
            }
            _ => self.panes.vertical.area,
        }
    }
    fn hit(
        &self,
        catalog: &SchematicCatalog<'_>,
        context: SchematicContext,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
    ) -> Option<Hit> {
        self.controls(catalog, context, metrics, bundle)
            .into_iter()
            .find(|control| {
                let bounds = if matches!(control.hit, Hit::RemoveLabel(..)) {
                    self.ui.remove_label_button(control.bounds)
                } else {
                    control.bounds
                };
                control.enabled
                    && bounds.contains(self.ui.pointer[0], self.ui.pointer[1])
                    && (!control.clipped
                        || self
                            .control_clip(control, metrics, bundle)
                            .contains(self.ui.pointer[0], self.ui.pointer[1]))
            })
            .map(|control| control.hit)
    }
    fn use_schematic(index: usize, allowed: bool) -> SchematicCommand {
        if allowed {
            SchematicCommand::Use(index)
        } else {
            SchematicCommand::Info("@schematic.disabled".into())
        }
    }
    fn accept(&self) -> io::Result<Option<SchematicCommand>> {
        let Screen::Edit {
            index,
            name,
            description,
        } = &self.screen
        else {
            return Ok(None);
        };
        if name.text_utf16().is_empty()
            || name.composition.is_some()
            || description.composition.is_some()
        {
            return Ok(None);
        }
        Ok(Some(SchematicCommand::SaveMetadata {
            index: *index,
            name: name.text().map_err(io::Error::other)?,
            description: description.text().map_err(io::Error::other)?,
        }))
    }
    fn field_input(
        &mut self,
        event: &UiInput,
        metrics: &impl TextMetrics,
        actions: &mut Vec<UiAction>,
    ) -> io::Result<()> {
        let input = |field: &mut TextField, bounds: Bounds| {
            field.scale = self.ui.scale;
            field.mobile = self.mobile;
            field.set_bounds(bounds, metrics);
            if matches!(event, UiInput::PointerDown) {
                let [x, y] = self.ui.pointer;
                field.input(&UiInput::PointerMoved { x, y }, metrics);
                if !bounds.contains(x, y) {
                    field.set_focused(false);
                }
            }
            field.input(event, metrics)
        };
        let search_bounds = self.search_bounds();
        let name_bounds = self.edit_field(false);
        let description_bounds = self.edit_field(true);
        match &mut self.screen {
            Screen::Library => {
                let response = input(&mut self.search_field, search_bounds);
                if response.changed {
                    self.search = self.search_field.text().map_err(io::Error::other)?;
                    self.panes.vertical = ScrollPane::default();
                }
                for command in response.commands {
                    match command {
                        TextFieldCommand::Typed(_) => {}
                        TextFieldCommand::TraverseFocus { .. } => actions.push(
                            UiAction::TextFieldCommand(TextFieldCommand::OnscreenKeyboard(false)),
                        ),
                        command => actions.push(UiAction::TextFieldCommand(command)),
                    }
                }
            }
            Screen::Edit {
                name, description, ..
            } => {
                let first = input(name, name_bounds);
                let second = input(description, description_bounds);
                for command in first.commands.into_iter().chain(second.commands) {
                    match command {
                        TextFieldCommand::Typed(_) => {}
                        TextFieldCommand::TraverseFocus { .. } => {
                            let to_description = name.focused();
                            name.set_focused(!to_description);
                            description.set_focused(to_description);
                            if to_description {
                                description.select_all();
                            } else {
                                name.select_all();
                            }
                        }
                        command => actions.push(UiAction::TextFieldCommand(command)),
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub fn input(
        &mut self,
        event: UiInput,
        catalog: &SchematicCatalog<'_>,
        context: SchematicContext,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
        menus: &mut Menus,
    ) -> io::Result<Vec<UiAction>> {
        if let UiInput::PointerMoved { x, y } = &event {
            self.ui.pointer = [*x, *y];
        }
        if self.tags.shown() {
            let command = match self
                .tags
                .input(event, catalog, &self.ui, metrics, bundle, menus)
            {
                Some(TagAction::Command(command)) => Some(SchematicCommand::Tags(command)),
                Some(TagAction::SetLabel { index, tag }) => Some(SchematicCommand::SetLabel {
                    index,
                    tag,
                    present: true,
                }),
                Some(TagAction::Filter(tag)) => {
                    self.selected_tags = vec![tag];
                    self.panes.vertical = ScrollPane::default();
                    None
                }
                None => None,
            };
            return Ok(command
                .into_iter()
                .map(UiAction::SchematicCommand)
                .collect());
        }
        let mut actions = Vec::new();
        if matches!(
            event,
            UiInput::KeyEnter
                | UiInput::KeyShiftEnter
                | UiInput::TextField(TextFieldInput::KeyDown {
                    key: TextFieldKey::Enter,
                    ..
                })
        ) && matches!(&self.screen, Screen::Edit { description, .. } if !description.focused())
        {
            return Ok(self
                .accept()?
                .into_iter()
                .map(UiAction::SchematicCommand)
                .collect());
        }
        self.field_input(&event, metrics, &mut actions)?;
        let command = match event {
            UiInput::PointerRightDown => {
                self.clear_search(metrics);
                None
            }
            UiInput::KeyEscape => self.back(),
            UiInput::Scroll { amount } => {
                let [x, y] = self.ui.pointer;
                if self.pane().contains(x, y) && !self.panes.over_labels([x, y]) {
                    self.panes.vertical.wheel(0.0, amount);
                }
                None
            }
            UiInput::PointerMoved { .. } => {
                if self.panes.drag(self.ui.pointer) {
                    self.pressed = None;
                }
                None
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(catalog, context, metrics, bundle);
                if !matches!(self.pressed, Some(Hit::Back | Hit::Import))
                    && self.panes.press(self.ui.pointer)
                {
                    self.pressed = None;
                }
                None
            }
            UiInput::PointerUp => {
                if self.panes.release(self.ui.pointer) {
                    self.pressed = None;
                }
                let pressed = self.pressed.take();
                if pressed != self.hit(catalog, context, metrics, bundle) {
                    return Ok(actions);
                }
                match pressed {
                    Some(Hit::Back) => self.back(),
                    Some(Hit::Import) => {
                        self.show_import();
                        None
                    }
                    Some(Hit::EditTags) => {
                        self.tags.show_all();
                        None
                    }
                    Some(Hit::Filter(tag)) => {
                        if self.selected_tags.contains(&tag) {
                            self.selected_tags.retain(|selected| selected != &tag);
                        } else {
                            self.selected_tags.push(tag);
                        }
                        self.panes.vertical = ScrollPane::default();
                        None
                    }
                    Some(Hit::Select(index)) if !context.menu => {
                        Some(Self::use_schematic(index, context.schematics_allowed))
                    }
                    Some(Hit::Select(index) | Hit::Info(index)) => {
                        self.show_info(index);
                        None
                    }
                    Some(Hit::Export(index)) => {
                        self.show_export(index);
                        None
                    }
                    Some(Hit::Edit(index)) => {
                        self.show_edit(index, &catalog.schematics[index].borrow(), metrics);
                        None
                    }
                    Some(Hit::Delete(index)) => {
                        let schematic = catalog.schematics[index].borrow();
                        if let Some(mod_name) = &schematic.mod_name {
                            Some(SchematicCommand::Info(
                                bundle.format("mod.item.remove", &[mod_name]),
                            ))
                        } else {
                            menus.confirm(
                                "@confirm",
                                "@schematic.delete.confirm",
                                MenuCommand::Schematic(SchematicCommand::Delete(index)),
                            );
                            None
                        }
                    }
                    Some(Hit::AddLabel(index)) => {
                        self.tags.show_add(index);
                        None
                    }
                    Some(Hit::RemoveLabel(index, tag)) => Some(SchematicCommand::SetLabel {
                        index,
                        tag,
                        present: false,
                    }),
                    Some(Hit::ImportClipboard) => {
                        drop(self.back());
                        Some(SchematicCommand::ImportClipboard)
                    }
                    Some(Hit::ImportFiles) => Some(SchematicCommand::ImportFiles),
                    Some(Hit::ExportClipboard(index)) => {
                        drop(self.back());
                        Some(SchematicCommand::ExportClipboard(index))
                    }
                    Some(Hit::ExportFile(index)) => {
                        drop(self.back());
                        Some(SchematicCommand::ExportFile(index))
                    }
                    #[cfg(not(any(target_os = "android", target_os = "ios")))]
                    Some(Hit::ViewListing(index)) => Some(SchematicCommand::ViewListing(index)),
                    #[cfg(not(any(target_os = "android", target_os = "ios")))]
                    Some(Hit::Publish(index)) => Some(SchematicCommand::Publish(index)),
                    #[cfg(not(any(target_os = "android", target_os = "ios")))]
                    Some(Hit::OpenWorkshop) => Some(SchematicCommand::OpenWorkshop),
                    Some(Hit::Accept) => self.accept()?,
                    None => None,
                }
            }
            _ => None,
        };
        actions.extend(command.map(UiAction::SchematicCommand));
        Ok(actions)
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        catalog: &SchematicCatalog<'_>,
        context: SchematicContext,
        details: &SchematicDetails<'_>,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        render_preview: &mut impl FnMut(&SchematicHandle, &mut DrawList, Bounds),
    ) {
        list.z = Layer::MAX + 1.0;
        if self.rebuild_labels
            && let Screen::Info(index) | Screen::Edit { index, .. } = self.screen
        {
            // buildTags sorts the actual Seq, so later save/export observes the same order.
            catalog.schematics[index]
                .borrow_mut()
                .labels
                .sort_by_key(|tag| catalog.tags.iter().position(|candidate| candidate == tag));
            self.panes.labels = ScrollPane::default();
            self.rebuild_labels = false;
        }
        let title = match &self.screen {
            Screen::Library => bundle.resolve("@schematics").to_string(),
            Screen::Info(index) => format!(
                "[[{}] {}",
                bundle.resolve("@schematic"),
                catalog.schematics[*index].borrow().name()
            ),
            Screen::Import => bundle.resolve("@editor.import").into(),
            Screen::Export(_) => bundle.resolve("@editor.export").into(),
            Screen::Edit { .. } => bundle.resolve("@schematic.edit").into(),
        };
        self.ui.frame(list, &title, styles);
        let s = self.ui.scale;
        self.ui.button_padding = assets.drawable_padding("button").map(|v| v * s);
        self.ui.button_min_width = assets.region("button").width * s;
        if let Screen::Info(index) | Screen::Edit { index, .. } = self.screen {
            self.panes.label_pref = catalog.schematics[index]
                .borrow()
                .labels
                .iter()
                .map(|tag| self.ui.tag_width(tag, metrics, true) + 6.0 * s)
                .sum();
        }
        self.panes
            .vertical
            .set_style(styles.get("defaultPane"), assets, s);
        self.panes
            .labels
            .set_style(styles.get("noBarPane"), assets, s);
        match &self.screen {
            Screen::Library => {
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code("zoom").unwrap(),
                    [32.0 * s, self.ui.height - 86.0 * s],
                );
                let search = self.search_bounds();
                self.search_field.style =
                    TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
                self.search_field.message_text = Some(bundle.resolve("@schematic.search").into());
                self.search_field.scale = s;
                self.search_field.set_bounds(search, metrics);
                self.search_field.draw(list, metrics, 1.0);
                list.color = WHITE;
                list.text(
                    bundle.resolve("@schematic.tags"),
                    [20.0 * s, self.ui.height - 137.0 * s],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                let visible = self.visible_indices(catalog.schematics);
                let height = visible.len().div_ceil(self.columns()) as f32 * 258.0 * s;
                self.panes.layout(self.pane(), height, false);
                let width = catalog
                    .tags
                    .iter()
                    .map(|tag| self.ui.tag_width(tag, metrics, false) + 4.0 * s)
                    .sum::<f32>();
                self.panes
                    .layout_labels(self.tag_bounds(metrics, bundle), width);
                list.push_clip(self.panes.vertical.area.rect());
                for (position, index) in visible.iter().copied().enumerate() {
                    let card = self.card(position);
                    if card.y > self.pane().y + self.pane().height
                        || card.y + card.height < self.pane().y
                    {
                        continue;
                    }
                    let [x, y] = self.ui.pointer;
                    let hovered = card.contains(x, y) && self.panes.vertical.area.contains(x, y);
                    list.cursor_hit(card.rect(), crate::ui::fonts::Cursor::Hand);
                    if hovered {
                        styles
                            .get("flati")
                            .drawable("over")
                            .unwrap()
                            .draw(list, card, s, 1.0);
                    } else {
                        list.color = WHITE;
                        list.nine_patch("pane", card.rect(), s);
                    }
                    let schematic = catalog.schematics[index].borrow();
                    let image = Bounds::new(card.x, card.y, card.width, 200.0 * s);
                    SchematicImage::default().draw(
                        list,
                        &catalog.schematics[index],
                        image,
                        s,
                        hovered,
                        render_preview,
                    );
                    let title = Bounds::new(
                        card.x + 4.0 * s,
                        card.y + 172.0 * s,
                        card.width - 8.0 * s,
                        24.0 * s,
                    );
                    styles.drawables["black3"].draw(list, title, s, 1.0);
                    list.color = WHITE;
                    list.text(
                        ellipsis(
                            schematic.name(),
                            title.width - 2.0 * s,
                            FontKind::Outline,
                            metrics,
                            s,
                        ),
                        [title.x + title.width / 2.0, title.y + title.height / 2.0],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Outline,
                    );
                }
                if visible.is_empty() {
                    list.color = Color::LIGHT_GRAY;
                    list.text(
                        bundle.resolve(
                            if !normalize(&self.search).is_empty() || !self.selected_tags.is_empty()
                            {
                                "@none.found"
                            } else {
                                "@none"
                            },
                        ),
                        [
                            self.ui.width / 2.0,
                            self.pane().y + self.pane().height - 30.0 * s,
                        ],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
                list.pop_clip();
            }
            Screen::Info(index) => self.draw_info(
                list,
                &catalog.schematics[*index],
                context,
                details,
                bundle,
                metrics,
                assets,
                render_preview,
            ),
            Screen::Edit { .. } => {
                let name_bounds = self.edit_field(false);
                let description_bounds = self.edit_field(true);
                let Screen::Edit {
                    name, description, ..
                } = &mut self.screen
                else {
                    unreachable!()
                };
                for (field, key, bounds, style) in [
                    (name, "@name", name_bounds, "defaultField"),
                    (
                        &mut **description,
                        "@editor.description",
                        description_bounds,
                        "areaField",
                    ),
                ] {
                    list.color = WHITE;
                    list.text(
                        bundle.resolve(key),
                        [bounds.x - 8.0 * s, bounds.y + bounds.height / 2.0],
                        s,
                        0.0,
                        align::RIGHT,
                        FontKind::Default,
                    );
                    field.style = TextFieldStyle::from_style(styles.get(style), assets, s);
                    field.scale = s;
                    field.set_bounds(bounds, metrics);
                    field.draw(list, metrics, 1.0);
                }
                let bounds = self.edit_field(false);
                list.color = WHITE;
                list.text(
                    bundle.resolve("@schematic.tags"),
                    [bounds.x - 8.0 * s, bounds.y + 86.0 * s],
                    s,
                    0.0,
                    align::RIGHT,
                    FontKind::Default,
                );
            }
            _ => {}
        }
        if matches!(self.screen, Screen::Info(_) | Screen::Edit { .. }) {
            let mut bounds = self.label_bounds(metrics, bundle);
            bounds.width -= 42.0 * s;
            self.panes.layout_labels(bounds, self.panes.label_pref);
        }
        let controls = self.controls(catalog, context, metrics, bundle);
        self.tooltip_targets.clear();
        for (id, control) in controls
            .iter()
            .enumerate()
            .filter(|(_, item)| !item.tooltip.is_empty())
        {
            let bounds = if control.clipped {
                intersection(control.bounds, self.control_clip(control, metrics, bundle))
            } else {
                control.bounds
            };
            if bounds.width > 0.0 && bounds.height > 0.0 {
                self.tooltip_targets
                    .push(self.tooltips.target(id, bounds, &control.tooltip));
            }
        }
        for control in controls
            .iter()
            .filter(|item| item.clipped)
            .chain(controls.iter().filter(|item| !item.clipped))
        {
            if matches!(control.hit, Hit::Select(_)) {
                continue;
            }
            if control.clipped {
                list.push_clip(self.control_clip(control, metrics, bundle).rect());
            }
            if matches!(self.screen, Screen::Library) && control.clipped && control.icon.is_some() {
                let state = if self.pressed.as_ref() == Some(&control.hit) {
                    "imageDownColor"
                } else if control
                    .bounds
                    .contains(self.ui.pointer[0], self.ui.pointer[1])
                {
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
            } else if matches!(control.hit, Hit::RemoveLabel(..)) {
                list.color = WHITE;
                list.nine_patch("button", control.bounds.rect(), s);
                list.text(
                    &control.label,
                    [
                        control.bounds.x + self.ui.button_padding[0],
                        control.bounds.y + control.bounds.height / 2.0,
                    ],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                let cancel = self.ui.remove_label_button(control.bounds);
                list.cursor_hit(cancel.rect(), crate::ui::fonts::Cursor::Hand);
                let state = if self.pressed.as_ref() == Some(&control.hit) {
                    "imageDownColor"
                } else if cancel.contains(self.ui.pointer[0], self.ui.pointer[1]) {
                    "imageOverColor"
                } else {
                    "imageUpColor"
                };
                list.color = styles.get("emptyi").color(state).unwrap();
                crate::ui::icon_draw::centered_font(
                    list,
                    icon_code("cancelSmall").unwrap(),
                    FontKind::Default,
                    [
                        cancel.x + cancel.width / 2.0,
                        cancel.y + cancel.height / 2.0,
                    ],
                );
            } else {
                self.ui.button(
                    list,
                    control.bounds,
                    &control.label,
                    control.icon,
                    control.enabled,
                    control.checked,
                    styles,
                );
            }
            if control.clipped {
                list.pop_clip();
            }
        }
        self.panes
            .vertical
            .draw_bars(list, styles.get("defaultPane"), s, WHITE);
        if self.tags.shown() {
            list.z += 1.0;
            self.tags.draw(
                list,
                catalog,
                &self.ui,
                metrics,
                bundle,
                styles,
                &mut self.tooltip_targets,
            );
        }
        list.reset();
    }
    fn draw_info(
        &mut self,
        list: &mut DrawList,
        handle: &SchematicHandle,
        context: SchematicContext,
        details: &SchematicDetails<'_>,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        render_preview: &mut impl FnMut(&SchematicHandle, &mut DrawList, Bounds),
    ) {
        let schematic = handle.borrow();
        let s = self.ui.scale;
        let bounds = self.pane();
        let requirements = schematic
            .requirements(details.blocks, details.items.len())
            .to_seq();
        let line = metrics.line_height(FontKind::Default, s);
        let item_size = 32.0 * s;
        let row_height = item_size.max(line);
        let requirements_height = requirements.len().div_ceil(4) as f32 * row_height;
        // Table lays out four image/label pairs per row, sharing column widths.
        let mut columns = [0.0_f32; 4];
        let mut labels = Vec::with_capacity(requirements.len());
        for (index, stack) in requirements.iter().enumerate() {
            let text = match details.core_items {
                Some(items)
                    if !context.menu
                        && !details.infinite_resources
                        && !items.has_amount(stack.item, stack.amount) =>
                {
                    format!(
                        "[scarlet]{}[lightgray]/{}",
                        items.get(stack.item).min(stack.amount),
                        stack.amount
                    )
                }
                _ => format!("[lightgray]{}", stack.amount),
            };
            let width = metrics.width(&text, FontKind::Default, s) + item_size + 6.0 * s;
            columns[index % 4] = columns[index % 4].max(width);
            labels.push(text);
        }
        let power_icon = icon_code("powerSmall").unwrap();
        let glyph = assets.glyph_min_size(power_icon, FontKind::Default);
        let power = [
            (
                schematic.power_production(details.power_production) * 60.0,
                Pal::POWER_LIGHT,
                "+",
            ),
            (
                schematic.power_consumption(details.blocks) * 60.0,
                Pal::REMOVE,
                "-",
            ),
        ]
        .into_iter()
        .filter(|(amount, _, _)| !Mathf::zero(*amount))
        .map(|(amount, color, sign)| {
            let text = format!("{sign}{}", auto_fixed(amount, 2));
            let width = glyph + 3.0 * s + metrics.width(&text, FontKind::Default, s);
            (text, color, width)
        })
        .collect::<Vec<_>>();
        let power_height = if power.is_empty() {
            0.0
        } else {
            line.max(glyph)
        };
        let [preview_width, preview_height] =
            SchematicRenderer::size(&schematic).map(|n| (n as f32).min(800.0) * s);
        let measure = |width: f32| {
            let description = if schematic.description().is_empty() {
                0.0
            } else {
                let wrap = (500.0 * s).min(width - 16.0 * s);
                20.0 * s
                    + metrics.wrapped_height(schematic.description(), FontKind::Default, s, wrap)
            };
            line + 54.0 * s
                + preview_height
                + requirements_height
                + 12.0 * s
                + power_height
                + description
        };
        self.panes.layout(bounds, measure(bounds.width), true);
        let pane = self.panes.vertical.area;
        if pane.width != bounds.width {
            self.panes.layout(bounds, measure(pane.width), true);
        }
        let top = self.panes.top;
        let center = pane.x + pane.width / 2.0;
        let preview_width = preview_width.min(pane.width);
        list.push_clip(pane.rect());
        list.color = Color::LIGHT_GRAY;
        list.text(
            bundle.format(
                "schematic.info",
                &[
                    &schematic.width.to_string(),
                    &schematic.height.to_string(),
                    &schematic.tiles.len().to_string(),
                ],
            ),
            [center, top - line / 2.0],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.color = WHITE;
        list.text(
            bundle.resolve("@schematic.tags"),
            [
                self.label_bounds(metrics, bundle).x - 4.0 * s,
                top - line - 27.0 * s,
            ],
            s,
            0.0,
            align::RIGHT,
            FontKind::Default,
        );
        let image = Bounds::new(
            center - preview_width / 2.0,
            top - line - 54.0 * s - preview_height,
            preview_width,
            preview_height,
        );
        SchematicImage::default().draw(list, handle, image, s, false, render_preview);
        let left = center - columns.iter().sum::<f32>() / 2.0;
        let mut y = image.y - 6.0 * s;
        for (index, (stack, text)) in requirements.iter().zip(labels).enumerate() {
            let x = left + columns[..index % 4].iter().sum::<f32>();
            let row_y = y - ((index / 4) as f32 + 0.5) * row_height;
            list.color = WHITE;
            let icon = details.items[stack.item as usize].ui_icon.as_ref().unwrap();
            list.sprite(
                &icon.name,
                x + item_size / 2.0,
                row_y,
                item_size,
                item_size,
                0.0,
            );
            list.text(
                text,
                [x + item_size + 2.0 * s, row_y],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        y -= requirements_height + 6.0 * s;
        if !power.is_empty() {
            let width = power.iter().map(|entry| entry.2).sum::<f32>()
                + if power.len() == 2 { 15.0 * s } else { 0.0 };
            let mut x = center - width / 2.0;
            let row_y = y - power_height / 2.0;
            for (text, color, width) in power {
                list.color = color;
                crate::ui::icon_draw::centered_font(
                    list,
                    power_icon,
                    FontKind::Default,
                    [x + glyph / 2.0, row_y],
                );
                list.text(
                    text,
                    [x + glyph + 3.0 * s, row_y],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                x += width + 15.0 * s;
            }
            y -= power_height;
        }
        if !schematic.description().is_empty() {
            y -= 20.0 * s;
            let width = (500.0 * s).min(pane.width - 16.0 * s);
            list.color = Color::LIGHT_GRAY;
            list.text_wrapped(
                schematic.description(),
                [center - width / 2.0, y],
                width,
                s,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
        }
        list.pop_clip();
    }
}

pub(super) fn intersection(a: Bounds, b: Bounds) -> Bounds {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    Bounds::new(
        x,
        y,
        ((a.x + a.width).min(b.x + b.width) - x).max(0.0),
        ((a.y + a.height).min(b.y + b.height) - y).max(0.0),
    )
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|character| !"`~!@#$%^&*()-_=+{}|;:'\",<.>/?".contains(*character))
        .collect()
}
