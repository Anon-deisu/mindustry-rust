// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java
use super::{
    full_text_dialog::label_text,
    schematic_preview::SchematicImage,
    schematic_tags::{SchematicIconTag, SchematicTagCommand, SchematicTags, TagAction},
};
use std::time::Instant;
use crate::{
    ctype::ContentRef,
    arc::{graphics::Color, util::strings::auto_fixed, scene::ui::{
        scroll_pane::{DrawableMetrics, ScrollPane},
        text_area::TextArea,
        text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
    }},
    game::{Schematic, SchematicHandle},
    graphics::{
        Layer, Pal,
        draw::{DrawList, FontKind, align},
        schematic_renderer::SchematicRenderer,
    },
    type_::{ItemStore, ItemSeq},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        menu_builder::{MenuAssetSource, PaneGesture, pane_bounds},
    },
    world::BlockStore,
};

/// No filesystem, clipboard or build state is owned by the dialog. Indices name
/// entries in the borrowed canonical library for the duration of one command.
#[derive(Clone, Debug, PartialEq)]
pub enum SchematicCommand {
    Use(usize),
    CreateCaptured { name: String },
    ReplaceCaptured,
    ImportClipboard(String),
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
    OpenWorkshop,
    ViewListing(usize),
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
pub struct SchematicContext<'a> {
    pub menu: bool,
    pub schematics_allowed: bool,
    pub poll_search_shortcut: bool,
    pub clipboard_schematic: Option<&'a str>,
    pub workshop: bool,
}

pub struct SchematicDetails<'a> {
    pub blocks: &'a BlockStore,
    pub items: &'a ItemStore,
    pub core_items: Option<&'a ItemSeq>,
    pub infinite_resources: bool,
    /// PowerGenerator.getDisplayedPowerProduction; non-generators return zero.
    pub power_production: &'a dyn Fn(&ContentRef) -> f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Search,
    Name,
    Description,
}

#[derive(Clone)]
enum Screen {
    Library,
    Info(usize),
    Import,
    Export(usize),
    Edit {
        index: usize,
        name: String,
        description: String,
    },
    Delete(usize),
    Create { name: String },
    ReplaceCaptured,
}

#[derive(Clone, PartialEq)]
enum Hit {
    Back,
    Import,
    EditTags,
    Field(Field),
    Filter(String),
    Select(usize),
    Info(usize),
    Export(usize),
    Edit(usize),
    Delete(usize),
    ViewListing(usize),
    AddLabel(usize),
    RemoveLabel(usize, String),
    ImportClipboard,
    ImportFiles,
    ExportClipboard(usize),
    ExportFile(usize),
    Publish(usize),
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
}

impl SchematicUi {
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
        self.button_content(list, bounds, label, icon, enabled);
    }
    fn button_content(
        &self, list: &mut DrawList, bounds: Bounds, label: &str, icon: Option<&str>, enabled: bool,
    ) {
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
    pub fn field(
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        value: &str,
        focused: bool,
        multiline: bool,
        styles: &Styles,
    ) {
        styles
            .get(if multiline {
                "areaField"
            } else {
                "defaultField"
            })
            .drawable("background")
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        if focused {
            list.color = Pal::ACCENT;
            list.rect(bounds.x, bounds.y, bounds.width, 2.0 * self.scale);
        }
        list.push_clip(bounds.rect());
        list.color = WHITE;
        if multiline {
            list.text_wrapped(
                value,
                [
                    bounds.x + 6.0 * self.scale,
                    bounds.y + bounds.height - 10.0 * self.scale,
                ],
                bounds.width - 12.0 * self.scale,
                self.scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
        } else {
            list.text(
                value,
                [bounds.x + 6.0 * self.scale, bounds.y + bounds.height / 2.0],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
    }
    pub fn tooltip(&self, list: &mut DrawList, text: &str, metrics: &impl TextMetrics) {
        let width = metrics.width(text, FontKind::Default, self.scale) + 16.0 * self.scale;
        let height = metrics.line_height(FontKind::Default, self.scale) + 12.0 * self.scale;
        let x = (self.pointer[0] - width / 2.0).clamp(0.0, (self.width - width).max(0.0));
        let y = (self.pointer[1] + 20.0 * self.scale).min(self.height - height);
        list.color = Color::BLACK;
        list.rect(x, y, width, height);
        list.color = WHITE;
        list.text(
            text,
            [x + width / 2.0, y + height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
}

/// The info dialog owns its pane while Edit or Export is above it.
struct InfoPane {
    scroll: ScrollPane,
    gesture: Option<PaneGesture>,
    last_frame: Instant,
    labels: Bounds,
    label_scroll: f32,
    power_icon_size: f32,
}

impl Default for InfoPane {
    fn default() -> Self {
        Self {
            scroll: ScrollPane { disable: [true, false], ..ScrollPane::default() },
            gesture: None,
            last_frame: Instant::now(),
            labels: Bounds::default(),
            label_scroll: 0.0,
            power_icon_size: 0.0,
        }
    }
}

impl InfoPane {
    fn layout(&mut self, pane: Bounds, content_height: impl Fn(f32) -> f32) -> f32 {
        let scroll = &mut self.scroll;
        let old_max = scroll.max[1];
        let mut height = content_height(pane.width);
        scroll.layout(pane.width, pane.height, [pane.width, height]);
        // The vertical track takes width away from the wrapped description.
        if scroll.scroll[1] {
            let wrapped = content_height(scroll.area[0]);
            if wrapped != height {
                height = wrapped;
                scroll.layout(pane.width, pane.height, [pane.width, height]);
            }
        }
        if scroll.max[1] != old_max {
            scroll.set_scroll(1, scroll.amount[1]);
            scroll.update_visual_scroll();
        }
        let now = Instant::now();
        scroll.act(now.duration_since(self.last_frame).as_secs_f32());
        self.last_frame = now;
        scroll.prepare_draw();
        height
    }

    fn pointer(&mut self, event: &UiInput, pane: Bounds, point: [f32; 2]) -> bool {
        let [x, y] = point;
        let scroll = &mut self.scroll;
        match event {
            UiInput::PointerDown if pane.contains(x, y) => {
                if scroll.pointer_down(x - pane.x, y - pane.y, 0, true) {
                    return true;
                }
                scroll.gesture_touch_down();
                self.gesture = Some(PaneGesture::new(0, point, 0, Instant::now()));
            }
            UiInput::PointerMoved { .. } => {
                if scroll.pointer_dragged(x - pane.x, y - pane.y, 0) {
                    return true;
                }
                if let Some(gesture) = &mut self.gesture
                    && let Some([_, dy]) = gesture.dragged(point, 0, Instant::now(), scroll.half_tap_square_size)
                {
                    scroll.panning = true;
                    return scroll.pan(0.0, dy);
                }
            }
            UiInput::PointerUp => {
                if scroll.pointer_up(0) {
                    return true;
                }
                if let Some(mut gesture) = self.gesture.take() {
                    return gesture.up(point, 0, Instant::now(), scroll);
                }
            }
            _ => {}
        }
        false
    }
}

pub struct SchematicsDialog {
    pub shown: bool,
    pub should_pause: bool,
    pub tags: SchematicTags,
    captured: Option<SchematicHandle>,
    replacement: Option<SchematicHandle>,
    ui: SchematicUi,
    screen: Screen,
    history: Vec<Screen>,
    search: String,
    search_editor: Option<TextField>,
    search_right_down: bool,
    library_scroll: f32,
    name_editor: Option<TextField>,
    description_editor: Option<TextArea>,
    field_style: TextFieldStyle,
    area_style: TextFieldStyle,
    text_commands: Vec<TextFieldCommand>,
    selected_tags: Vec<String>,
    focus: Option<Field>,
    info: InfoPane,
    tag_scroll: f32,
    edit_label_scroll: f32,
    pressed: Option<Hit>,
}

impl Default for SchematicsDialog {
    fn default() -> Self {
        Self {
            shown: false,
            should_pause: true,
            tags: SchematicTags::default(),
            captured: None,
            replacement: None,
            ui: SchematicUi {
                width: 0.0,
                height: 0.0,
                scale: 1.0,
                pointer: [0.0, 0.0],
            },
            screen: Screen::Library,
            history: Vec::new(),
            search: String::new(),
            search_editor: None,
            search_right_down: false,
            library_scroll: 0.0,
            name_editor: None,
            description_editor: None,
            field_style: TextFieldStyle::default(),
            area_style: TextFieldStyle::default(),
            text_commands: Vec::new(),
            selected_tags: Vec::new(),
            focus: None,
            info: InfoPane::default(),
            tag_scroll: 0.0,
            edit_label_scroll: 0.0,
            pressed: None,
        }
    }
}

impl SchematicsDialog {
    pub(crate) fn base_dialog_visibility(&self) -> [bool; 5] {
        let contains = |test: fn(&Screen) -> bool| {
            self.shown && (test(&self.screen) || self.history.iter().any(test))
        };
        [contains(|screen| matches!(screen, Screen::Library)),
            self.info_shown(),
            contains(|screen| matches!(screen, Screen::Import)),
            contains(|screen| matches!(screen, Screen::Export(_))),
            contains(|screen| matches!(screen, Screen::Edit { .. }))]
    }

    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        if matches!(self.screen, Screen::Info(_)) {
            let s = self.ui.scale;
            let metric = |name: &str| {
                let region = assets.region(name);
                DrawableMetrics {
                    min_width: region.width * s,
                    min_height: region.height * s,
                    ..DrawableMetrics::default()
                }
            };
            self.info.scroll.style.v_scroll = Some(metric("scroll"));
            self.info.scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
            self.info.power_icon_size = assets.glyph_min_size(icon_code("powerSmall").unwrap(), FontKind::Default);
        }
        self.field_style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.ui.scale);
        self.area_style = TextFieldStyle::from_style(styles.get("areaField"), assets, self.ui.scale);
        self.tags.set_text_styles(styles, assets, self.ui.scale);
    }
    pub fn take_text_commands(&mut self) -> Vec<TextFieldCommand> {
        let mut commands = std::mem::take(&mut self.text_commands);
        commands.extend(self.tags.take_text_commands());
        commands
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for editor in [&mut self.search_editor, &mut self.name_editor].into_iter().flatten() {
            editor.cancel_native_repeat(field_id);
        }
        if let Some(editor) = &mut self.description_editor { editor.cancel_native_repeat(field_id); }
        self.tags.cancel_native_repeat(field_id);
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown { return None; }
        if self.tags.shown() { return self.tags.focused_text_field_id(); }
        match self.focus {
            Some(Field::Search) if matches!(self.screen, Screen::Library) => self.search_editor.as_ref(),
            Some(Field::Name) if matches!(self.screen, Screen::Edit { .. } | Screen::Create { .. }) => self.name_editor.as_ref(),
            Some(Field::Description) if matches!(self.screen, Screen::Edit { .. }) => self.description_editor.as_deref(),
            _ => None,
        }.filter(|editor| editor.focused()).map(TextField::instance_id)
    }
    fn reset_editors(&mut self) {
        self.name_editor = None;
        self.description_editor = None;
    }
    fn prepare_text(&mut self, metrics: &impl TextMetrics) {
        let search_bounds = self.search_bounds();
        let name_bounds = if matches!(self.screen, Screen::Create { .. }) { self.capture_field() } else { self.edit_field(false) };
        let description_bounds = self.edit_field(true);
        match &mut self.screen {
            Screen::Library => {
                let editor = self.search_editor.get_or_insert_with(|| TextField::new(&self.search, metrics));
                editor.style = self.field_style.clone();
                editor.scale = self.ui.scale;
                editor.bounds = search_bounds;
            }
            Screen::Edit { name, description, .. } => {
                // Arc filters the initial text even when the user accepts without typing.
                let editor = self.name_editor.get_or_insert_with(|| {
                    let editor = TextField::new(name, metrics);
                    *name = editor.text().unwrap();
                    editor
                });
                editor.style = self.field_style.clone();
                editor.scale = self.ui.scale;
                editor.bounds = name_bounds;
                let editor = self.description_editor.get_or_insert_with(|| {
                    let editor = TextArea::new(description, metrics);
                    *description = editor.text().unwrap();
                    editor
                });
                editor.style = self.area_style.clone();
                editor.scale = self.ui.scale;
                editor.bounds = description_bounds;
            }
            Screen::Create { name } => {
                let editor = self.name_editor.get_or_insert_with(|| TextField::new(name, metrics));
                editor.max_length = 1000;
                editor.style = self.field_style.clone();
                editor.scale = self.ui.scale;
                editor.bounds = name_bounds;
            }
            _ => {}
        }
        let active = self.shown && !self.tags.shown();
        if let Some(editor) = &mut self.search_editor {
            editor.set_focused(active && matches!(self.screen, Screen::Library) && self.focus == Some(Field::Search));
            editor.prepare(metrics);
            editor.input(&UiInput::PointerMoved { x: self.ui.pointer[0], y: self.ui.pointer[1] }, metrics);
        }
        if let Some(editor) = &mut self.name_editor {
            editor.set_focused(active && matches!(self.screen, Screen::Edit { .. } | Screen::Create { .. }) && self.focus == Some(Field::Name));
            editor.prepare(metrics);
            editor.input(&UiInput::PointerMoved { x: self.ui.pointer[0], y: self.ui.pointer[1] }, metrics);
        }
        if let Some(editor) = &mut self.description_editor {
            editor.set_focused(active && matches!(self.screen, Screen::Edit { .. }) && self.focus == Some(Field::Description));
            editor.prepare(metrics);
            editor.input(&UiInput::PointerMoved { x: self.ui.pointer[0], y: self.ui.pointer[1] }, metrics);
        }
    }
    fn input_text(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> bool {
        let mut responses = Vec::new();
        match self.screen {
            Screen::Library => responses.push((Field::Search, self.search_editor.as_mut().unwrap().input(event, metrics))),
            Screen::Edit { .. } => {
                responses.push((Field::Name, self.name_editor.as_mut().unwrap().input(event, metrics)));
                responses.push((Field::Description, self.description_editor.as_mut().unwrap().input(event, metrics)));
            }
            Screen::Create { .. } => responses.push((Field::Name, self.name_editor.as_mut().unwrap().input(event, metrics))),
            _ => {}
        }
        let mut handled = false;
        for (field, response) in responses {
            handled |= response.handled;
            if response.changed {
                match field {
                    Field::Search => {
                        self.search = self.search_editor.as_ref().unwrap().text().unwrap();
                    }
                    Field::Name => {
                        let value = self.name_editor.as_ref().unwrap().text().unwrap();
                        match &mut self.screen {
                            Screen::Edit { name, .. } | Screen::Create { name } => *name = value,
                            _ => unreachable!(),
                        }
                    }
                    Field::Description => {
                        let value = self.description_editor.as_ref().unwrap().text().unwrap();
                        let Screen::Edit { description, .. } = &mut self.screen else { unreachable!() };
                        *description = value;
                    }
                }
            }
            for command in response.commands {
                match command {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { .. } => {
                        self.focus = if matches!(self.screen, Screen::Edit { .. }) {
                            Some(if field == Field::Name { Field::Description } else { Field::Name })
                        } else { None };
                    }
                    command => self.text_commands.push(command),
                }
            }
        }
        handled
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.ui.width = width;
        self.ui.height = height;
        self.ui.scale = scale;
        self.library_scroll = 0.0;
        self.tag_scroll = 0.0;
        self.edit_label_scroll = 0.0;
    }
    pub fn show(&mut self) {
        self.captured = None;
        self.replacement = None;
        self.shown = true;
        self.screen = Screen::Library;
        self.history.clear();
        self.tags.hide();
        self.search.clear();
        self.search_editor = None;
        self.search_right_down = false;
        self.library_scroll = 0.0;
        self.reset_editors();
        self.focus = Some(Field::Search);
        self.tag_scroll = 0.0;
        self.edit_label_scroll = 0.0;
        self.pressed = None;
    }
    pub fn hide(&mut self) {
        self.captured = None;
        self.replacement = None;
        self.shown = false;
        self.reset_editors();
        self.search_editor = None;
        self.tags.hide();
        self.pressed = None;
        self.focus = None;
    }
    pub fn search(&self) -> &str {
        &self.search
    }
    pub fn selected_tags(&self) -> &[String] {
        &self.selected_tags
    }
    fn over_search(&self) -> bool {
        matches!(self.screen, Screen::Library)
            && self.search_bounds().contains(self.ui.pointer[0], self.ui.pointer[1])
    }
    /// Retains InputHandler.last's exact object while the name/replace dialogs are open.
    pub fn show_capture_save(&mut self, schematic: SchematicHandle) {
        self.show();
        self.captured = Some(schematic);
        self.screen = Screen::Create { name: String::new() };
        self.focus = Some(Field::Name);
    }
    pub fn captured_schematic(&self) -> &SchematicHandle {
        self.captured.as_ref().unwrap()
    }
    pub fn confirm_capture_replace(&mut self, schematic: SchematicHandle) {
        self.replacement = Some(schematic);
        self.reset_editors();
        self.screen = Screen::ReplaceCaptured;
        self.history.clear();
        self.focus = None;
        self.pressed = None;
    }
    pub fn capture_replacement(&self) -> &SchematicHandle {
        self.replacement.as_ref().unwrap()
    }
    pub fn show_info(&mut self, index: usize) {
        if !self.shown {
            self.show();
        }
        self.info = InfoPane::default();
        self.push(Screen::Info(index));
    }
    pub fn show_import(&mut self) {
        if !self.shown {
            self.show();
        }
        self.push(Screen::Import);
    }
    pub fn import_shown(&self) -> bool {
        self.shown && matches!(self.screen, Screen::Import)
    }
    pub fn show_export(&mut self, index: usize) {
        if !self.shown {
            self.show();
        }
        self.push(Screen::Export(index));
    }
    pub fn show_edit(&mut self, index: usize, schematic: &Schematic) {
        if !self.shown {
            self.show();
        }
        // showEdit leaves keyboard focus on the dialog until a field is clicked.
        self.push(Screen::Edit {
            index,
            name: schematic.name().into(),
            description: schematic.description().into(),
        });
    }
    /// InputHandler.showSchematicSave opens only the saved object's info dialog.
    pub fn capture_saved(&mut self, index: usize) {
        self.captured = None;
        self.replacement = None;
        self.reset_editors();
        self.screen = Screen::Info(index);
        self.info = InfoPane::default();
        self.focus = None;
    }
    /// FileChooser.submitMulti closes Import on selection, not on cancel.
    /// ClientLauncher also invokes importAndShow without an Import dialog.
    pub fn files_selected(&mut self) {
        if self.import_shown() {
            drop(self.back());
        }
    }
    pub fn imported(&mut self, last: Option<usize>) {
        // setup() rebuilds the panes without changing the search or selected tags.
        self.library_scroll = 0.0;
        self.tag_scroll = 0.0;
        if let Some(index) = last {
            self.show_info(index);
        }
    }
    pub fn info_shown(&self) -> bool {
        self.shown && (matches!(self.screen, Screen::Info(_))
            || self.history.iter().any(|screen| matches!(screen, Screen::Info(_))))
    }
    /// Closing the edit dialog leaves its original info dialog open. saveChanges
    /// has already sorted the library, so use the edited object's new index.
    pub fn metadata_saved(&mut self, index: usize) {
        drop(self.back());
        if let Screen::Info(selected) = &mut self.screen {
            *selected = index;
        }
    }
    /// Call only after the platform command completed, including its disk write.
    pub fn command_succeeded(&mut self, command: &SchematicCommand) {
        match command {
            SchematicCommand::Use(_) => self.hide(),
            SchematicCommand::Delete(_) => {
                // Close only the confirmation. Rebuilding the list does not focus search.
                drop(self.back());
            }
            SchematicCommand::SetLabel { .. } => {
                *self.label_scroll_mut() = 0.0;
                self.tags.hide();
            }
            SchematicCommand::Tags(command) => {
                if matches!(command, SchematicTagCommand::Create { schematic: Some(_), .. }) {
                    *self.label_scroll_mut() = 0.0;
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
            SchematicCommand::OpenWorkshop
            | SchematicCommand::Publish(_) => {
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
                    .all(|tag| schematic.labels.borrow().contains(tag))
                    && (self.search.is_empty() || normalize(&schematic.name()).contains(&search)))
                .then_some(index)
            })
            .collect()
    }
    fn push(&mut self, screen: Screen) {
        self.reset_editors();
        self.history
            .push(std::mem::replace(&mut self.screen, screen));
        if matches!(self.screen, Screen::Edit { .. }) {
            self.edit_label_scroll = 0.0;
        }
        self.pressed = None;
        self.focus = None;
    }
    fn back(&mut self) -> Option<SchematicCommand> {
        self.reset_editors();
        if let Some(screen) = self.history.pop() {
            if matches!(screen, Screen::Info(_)) {
                self.info.last_frame = Instant::now();
            }
            self.screen = screen;
            self.focus = matches!(self.screen, Screen::Create { .. }).then_some(Field::Name);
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
        let top = if matches!(self.screen, Screen::Library) {
            164.0
        } else {
            66.0
        };
        Bounds::new(
            16.0 * self.ui.scale,
            84.0 * self.ui.scale,
            self.ui.width - 32.0 * self.ui.scale,
            self.ui.height - (top + 84.0) * self.ui.scale,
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
    fn tag_scroll_limit(
        &self,
        catalog: &SchematicCatalog<'_>,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
        pane: Bounds,
    ) -> f32 {
        let s = self.ui.scale;
        let width = catalog.tags.iter()
            .map(|tag| metrics.width(label_text(tag, bundle), FontKind::Default, s) + 28.0 * s)
            .sum::<f32>();
        (width - pane.width).max(0.0)
    }
    // rebuildPane replaces the cards, not the library ScrollPane. Drawing and
    // hit testing must agree on its range after a filter, rename or deletion.
    fn library_rows(&mut self, schematics: &[SchematicHandle], delta: f32) -> Vec<usize> {
        let visible = self.visible_indices(schematics);
        let height = visible.len().div_ceil(self.columns()) as f32 * 258.0 * self.ui.scale;
        self.library_scroll = (self.library_scroll + delta)
            .clamp(0.0, (height - self.pane().height).max(0.0));
        visible
    }
    fn card(&self, position: usize, count: usize) -> Bounds {
        let s = self.ui.scale;
        let pane = self.pane();
        // Table.top() centers the occupied columns, with pad(4) on every side.
        let cols = self.columns().min(count);
        let left = (pane.width - cols as f32 * 208.0 * s) / 2.0;
        let x = left + ((position % cols) as f32 * 208.0 + 4.0) * s;
        let y = ((position / cols) as f32 * 258.0 + 4.0) * s;
        let height = (250.0 * s).round();
        Bounds::new(
            pane.x + x.round(),
            pane.y + pane.height + self.library_scroll - y.round() - height,
            (200.0 * s).round(),
            height,
        )
    }
    fn capture_dialog_bounds(&self) -> Bounds {
        let s = self.ui.scale;
        let width = if matches!(self.screen, Screen::Create { .. }) { 440.0 } else { 540.0 } * s;
        let height = 230.0 * s;
        Bounds::new((self.ui.width - width) / 2.0, (self.ui.height - height) / 2.0, width, height)
    }
    fn capture_field(&self) -> Bounds {
        let s = self.ui.scale;
        let dialog = self.capture_dialog_bounds();
        Bounds::new(self.ui.width / 2.0 - 200.0 * s, dialog.y + 80.0 * s, 400.0 * s, 50.0 * s)
    }
    fn capture_button(&self, index: usize) -> Bounds {
        let s = self.ui.scale;
        let width = if matches!(self.screen, Screen::Create { .. }) { 120.0 } else { 200.0 } * s;
        let padding = if matches!(self.screen, Screen::Create { .. }) { 4.0 } else { 2.0 } * s;
        Bounds::new(self.ui.width / 2.0 - width - padding + index as f32 * (width + 2.0 * padding),
            self.capture_dialog_bounds().y + 8.0 * s, width, 54.0 * s)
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
    fn label_scroll_mut(&mut self) -> &mut f32 {
        if matches!(self.screen, Screen::Info(_)) {
            &mut self.info.label_scroll
        } else {
            &mut self.edit_label_scroll
        }
    }
    fn label_width(&self, schematic: &Schematic, metrics: &impl TextMetrics, bundle: &Bundle) -> f32 {
        let s = self.ui.scale;
        schematic.labels.borrow().iter()
            .map(|tag| metrics.width(label_text(tag, bundle), FontKind::Default, s) + 58.0 * s)
            .sum()
    }
    fn label_bounds(&self) -> Bounds {
        let s = self.ui.scale;
        if matches!(self.screen, Screen::Edit { .. }) {
            let field = self.edit_field(false);
            Bounds::new(field.x, field.y + 65.0 * s, field.width, 42.0 * s)
        } else {
            self.info.labels
        }
    }
    fn label_clip(&self) -> Bounds {
        let mut bounds = self.label_bounds();
        bounds.width -= 46.0 * self.ui.scale;
        if matches!(self.screen, Screen::Info(_)) {
            intersection(bounds, pane_bounds(self.pane(), self.info.scroll.widget_area))
        } else {
            bounds
        }
    }
    fn controls(
        &mut self,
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
                    self.search_bounds(),
                    Hit::Field(Field::Search),
                    String::new(),
                    None,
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
                // tagsChanged rebuilds the buttons in the same horizontal pane.
                self.tag_scroll = self.tag_scroll.min(self.tag_scroll_limit(catalog, metrics, bundle, pane));
                let mut x = pane.x - self.tag_scroll;
                for tag in catalog.tags {
                    let label = label_text(tag, bundle);
                    let width = metrics.width(label, FontKind::Default, s) + 24.0 * s;
                    add(
                        Bounds::new(x, pane.y, width, 42.0 * s),
                        Hit::Filter(tag.clone()),
                        label.into(),
                        None,
                        String::new(),
                        true,
                        self.selected_tags.contains(tag),
                        true,
                    );
                    x += width + 4.0 * s;
                }
                let visible = self.library_rows(catalog.schematics, 0.0);
                for (position, index) in visible.iter().copied().enumerate() {
                    let card = self.card(position, visible.len());
                    let schematic = catalog.schematics[index].borrow();
                    for (button, (hit, icon, tooltip)) in [
                        (Hit::Info(index), "info", "@info.title"),
                        (Hit::Export(index), "upload", "@editor.export"),
                        (Hit::Edit(index), "pencil", "@schematic.edit"),
                        (
                            if schematic.steam_id().is_some() {
                                Hit::ViewListing(index)
                            } else {
                                Hit::Delete(index)
                            },
                            if schematic.steam_id().is_some() {
                                "link"
                            } else {
                                "trash"
                            },
                            if schematic.steam_id().is_some() {
                                "@view.workshop"
                            } else {
                                "@save.delete"
                            },
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        add(
                            Bounds::new(
                                card.x + (button as f32 * 50.0 * s).round(),
                                card.y + card.width,
                                (50.0 * s).round(),
                                (50.0 * s).round(),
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
                        Bounds::new(card.x, card.y, card.width, card.width),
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
                    (Hit::Edit(*index), "@edit", "pencil"),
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
            Screen::Create { name } => {
                add(self.capture_button(0), Hit::Back, bundle.resolve("@cancel").into(),
                    None, String::new(), true, false, false);
                add(self.capture_button(1), Hit::Accept, bundle.resolve("@ok").into(),
                    None, String::new(), !name.is_empty(), false, false);
                add(self.capture_field(), Hit::Field(Field::Name), String::new(),
                    None, String::new(), true, false, false);
            }
            Screen::Edit { name, .. } => {
                add(
                    self.ui.footer(0, 2),
                    Hit::Accept,
                    bundle.resolve("@ok").into(),
                    Some("ok"),
                    String::new(),
                    !name.is_empty(),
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
                add(
                    self.edit_field(false),
                    Hit::Field(Field::Name),
                    String::new(),
                    None,
                    String::new(),
                    true,
                    false,
                    false,
                );
                add(
                    self.edit_field(true),
                    Hit::Field(Field::Description),
                    String::new(),
                    None,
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
                                context.clipboard_schematic.is_some(),
                            ),
                            (Hit::ImportFiles, "@import.file", "download", true),
                        ];
                        if context.workshop {
                            buttons.push((Hit::OpenWorkshop, "@workshop.browse", "book", true));
                        }
                        buttons
                    }
                    Screen::Export(index) => {
                        let mut buttons = Vec::new();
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
            Screen::ReplaceCaptured => {
                add(self.capture_button(0), Hit::Back, bundle.resolve("@cancel").into(),
                    Some("cancel"), String::new(), true, false, false);
                add(self.capture_button(1), Hit::Accept, bundle.resolve("@ok").into(),
                    Some("ok"), String::new(), true, false, false);
            }
            Screen::Delete(_) => {
                add(
                    self.ui.footer(0, 2),
                    Hit::Back,
                    bundle.resolve("@cancel").into(),
                    Some("cancel"),
                    String::new(),
                    true,
                    false,
                    false,
                );
                add(
                    self.ui.footer(1, 2),
                    Hit::Accept,
                    bundle.resolve("@ok").into(),
                    Some("ok"),
                    String::new(),
                    true,
                    false,
                    false,
                );
            }
        }
        if let Screen::Info(index) | Screen::Edit { index, .. } = &self.screen {
            let pane = self.label_bounds();
            let schematic = catalog.schematics[*index].borrow();
            // buildTags sorts the shared Schematic.labels sequence itself: subsequent
            // saves/exports and existing aliases must observe the displayed tag order.
            let mut labels = schematic.labels.borrow_mut();
            labels.sort_by_key(|tag| catalog.tags.iter().position(|candidate| candidate == tag));
            let mut x = pane.x - if matches!(self.screen, Screen::Info(_)) {
                self.info.label_scroll
            } else {
                self.edit_label_scroll
            };
            for tag in labels.iter() {
                let label = label_text(tag, bundle);
                let width = metrics.width(label, FontKind::Default, s) + 52.0 * s;
                add(
                    Bounds::new(x, pane.y, width, 42.0 * s),
                    Hit::RemoveLabel(*index, tag.clone()),
                    label.into(),
                    Some("cancelSmall"),
                    bundle.resolve("@save.delete").into(),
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
                true,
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
            Hit::RemoveLabel(..) => self.label_clip(),
            Hit::AddLabel(_) if matches!(self.screen, Screen::Info(_)) =>
                pane_bounds(self.pane(), self.info.scroll.widget_area),
            _ => self.pane(),
        }
    }
    fn hit(
        &mut self,
        catalog: &SchematicCatalog<'_>,
        context: SchematicContext,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
    ) -> Option<Hit> {
        self.controls(catalog, context, metrics, bundle)
            .into_iter()
            .find(|control| {
                let bounds = if matches!(control.hit, Hit::RemoveLabel(..)) {
                    Bounds::new(
                        control.bounds.x + control.bounds.width - 42.0 * self.ui.scale,
                        control.bounds.y,
                        42.0 * self.ui.scale,
                        control.bounds.height,
                    )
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
    /// SchematicsDialog.setup uses the first filtered entry only while the
    /// library search field owns keyboard focus, never a name or tag editor.
    pub fn use_search_result(
        &self, schematics: &[SchematicHandle], schematics_allowed: bool,
    ) -> Option<SchematicCommand> {
        if self.tags.shown() || !matches!(self.screen, Screen::Library) || self.focus != Some(Field::Search) {
            return None;
        }
        self.visible_indices(schematics).first()
            .map(|index| self.use_schematic(*index, schematics_allowed))
    }
    fn use_schematic(&self, index: usize, schematics_allowed: bool) -> SchematicCommand {
        if schematics_allowed {
            SchematicCommand::Use(index)
        } else {
            SchematicCommand::Info("@schematic.disabled".into())
        }
    }
    fn accept(&self) -> Option<SchematicCommand> {
        match &self.screen {
            Screen::Edit {
                index,
                name,
                description,
            } if !name.is_empty() => Some(SchematicCommand::SaveMetadata {
                index: *index,
                name: name.clone(),
                description: description.clone(),
            }),
            Screen::Create { name } if !name.is_empty() => Some(SchematicCommand::CreateCaptured { name: name.clone() }),
            Screen::ReplaceCaptured => Some(SchematicCommand::ReplaceCaptured),
            Screen::Delete(index) => Some(SchematicCommand::Delete(*index)),
            _ => None,
        }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        catalog: &SchematicCatalog<'_>,
        context: SchematicContext,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
    ) -> Option<SchematicCommand> {
        if let UiInput::PointerMoved { x, y } = &event {
            self.ui.pointer = [*x, *y];
        }
        self.prepare_text(metrics);
        if self.tags.shown() {
            return match self.tags.input(event, catalog, &self.ui, metrics, bundle) {
                Some(TagAction::Command(command)) => Some(SchematicCommand::Tags(command)),
                Some(TagAction::SetLabel { index, tag }) => Some(SchematicCommand::SetLabel {
                    index,
                    tag,
                    present: true,
                }),
                Some(TagAction::Filter(tag)) => {
                    self.selected_tags = vec![tag];
                    None
                }
                Some(TagAction::Duplicate) => {
                    Some(SchematicCommand::Info("@schematic.tagexists".into()))
                }
                None => None,
            };
        }
        if matches!(self.screen, Screen::Info(_))
            && self.info.pointer(&event, self.pane(), self.ui.pointer)
        {
            self.pressed = None;
            return None;
        }
        if let UiInput::PointerDown = &event {
            self.focus = match self.hit(catalog, context, metrics, bundle) {
                Some(Hit::Field(field)) => Some(field),
                _ => None,
            };
        }
        self.prepare_text(metrics);
        if matches!(&event, UiInput::KeyEnter | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }))
            && self.focus != Some(Field::Description)
        {
            if matches!(self.screen, Screen::Library) {
                // In-game desktop search polls Binding.chat once per frame.
                if context.poll_search_shortcut { return None; }
                return self.use_search_result(catalog.schematics, context.schematics_allowed);
            }
            return self.accept();
        }
        if self.input_text(&event, metrics) {
            self.prepare_text(metrics);
            return None;
        }
        match event {
            UiInput::PointerRightDown => self.search_right_down = self.over_search(),
            UiInput::PointerRightUp => {
                if std::mem::take(&mut self.search_right_down)
                    && self.over_search() && !self.search.is_empty()
                {
                    self.search.clear();
                    let editor = self.search_editor.as_mut().unwrap();
                    editor.clear_text(metrics);
                    editor.composition = None;
                }
            }
            UiInput::KeyEscape => return self.back(),
            UiInput::Scroll { amount } => {
                let s = self.ui.scale;
                if matches!(self.screen, Screen::Library)
                    && self
                        .tag_bounds(metrics, bundle)
                        .contains(self.ui.pointer[0], self.ui.pointer[1])
                {
                    let limit = self.tag_scroll_limit(catalog, metrics, bundle, self.tag_bounds(metrics, bundle));
                    self.tag_scroll = (self.tag_scroll + amount * 40.0 * s).clamp(0.0, limit);
                } else if let Screen::Info(index) | Screen::Edit { index, .. } = self.screen {
                    let [x, y] = self.ui.pointer;
                    if self.label_clip().contains(x, y) {
                        let width = self.label_width(&catalog.schematics[index].borrow(), metrics, bundle);
                        let limit = width - self.label_bounds().width + 46.0 * s;
                        if limit > 0.0 {
                            let scroll = self.label_scroll_mut();
                            *scroll = (*scroll + amount * 40.0 * s).clamp(0.0, limit);
                            return None;
                        }
                    }
                    if matches!(self.screen, Screen::Info(_)) && self.pane().contains(x, y) {
                        self.info.scroll.wheel(0.0, amount);
                    }
                } else if matches!(self.screen, Screen::Library)
                    && self.pane().contains(self.ui.pointer[0], self.ui.pointer[1])
                {
                    self.library_rows(catalog.schematics, amount * 40.0 * s);
                }
            }
            UiInput::PointerDown => self.pressed = self.hit(catalog, context, metrics, bundle),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(catalog, context, metrics, bundle) {
                    match pressed {
                        Some(Hit::Back) => return self.back(),
                        Some(Hit::Import) => self.show_import(),
                        Some(Hit::EditTags) => self.tags.show_all(),
                        Some(Hit::Field(field)) => self.focus = Some(field),
                        Some(Hit::Filter(tag)) => {
                            if self.selected_tags.contains(&tag) {
                                self.selected_tags.retain(|selected| selected != &tag);
                            } else {
                                self.selected_tags.push(tag);
                            }
                        }
                        Some(Hit::Select(index)) => {
                            if context.menu {
                                self.show_info(index);
                            } else {
                                return Some(self.use_schematic(index, context.schematics_allowed));
                            }
                        }
                        Some(Hit::Info(index)) => self.show_info(index),
                        Some(Hit::Export(index)) => self.show_export(index),
                        Some(Hit::Edit(index)) => {
                            let schematic = catalog.schematics[index].borrow();
                            self.show_edit(index, &schematic);
                        }
                        Some(Hit::Delete(index)) => {
                            let schematic = catalog.schematics[index].borrow();
                            if let Some(mod_name) = &schematic.mod_name {
                                return Some(SchematicCommand::Info(
                                    bundle.format("mod.item.remove", &[mod_name]),
                                ));
                            }
                            self.push(Screen::Delete(index));
                        }
                        Some(Hit::AddLabel(index)) => self.tags.show_add(index),
                        Some(Hit::RemoveLabel(index, tag)) => {
                            return Some(SchematicCommand::SetLabel {
                                index,
                                tag,
                                present: false,
                            });
                        }
                        Some(Hit::ImportClipboard) => {
                            drop(self.back());
                            return Some(SchematicCommand::ImportClipboard(
                                context.clipboard_schematic.unwrap().to_owned(),
                            ));
                        }
                        Some(Hit::ImportFiles) => return Some(SchematicCommand::ImportFiles),
                        Some(Hit::ExportClipboard(index)) => {
                            drop(self.back());
                            return Some(SchematicCommand::ExportClipboard(index));
                        }
                        Some(Hit::ExportFile(index)) => {
                            drop(self.back());
                            return Some(SchematicCommand::ExportFile(index));
                        }
                        Some(Hit::ViewListing(index)) => {
                            return Some(SchematicCommand::ViewListing(index));
                        }
                        Some(Hit::Publish(index)) => return Some(SchematicCommand::Publish(index)),
                        Some(Hit::OpenWorkshop) => return Some(SchematicCommand::OpenWorkshop),
                        Some(Hit::Accept) => return self.accept(),
                        None => self.focus = None,
                    }
                }
            }
            _ => {}
        }
        None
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
        render_preview: &mut impl FnMut(&Schematic, &mut DrawList, Bounds),
    ) {
        self.prepare_text(metrics);
        list.z = Layer::MAX + 1.0;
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
            Screen::Delete(_) | Screen::ReplaceCaptured => bundle.resolve("@confirm").into(),
            Screen::Create { .. } => bundle.resolve("@schematic.add").into(),
        };
        if matches!(self.screen, Screen::Create { .. } | Screen::ReplaceCaptured) {
            let dialog = self.capture_dialog_bounds();
            styles.get("defaultDialog").drawable("stageBackground").unwrap().draw(list,
                Bounds::new(0.0, 0.0, self.ui.width, self.ui.height), self.ui.scale, 1.0);
            styles.get("defaultDialog").drawable("background").unwrap().draw(list, dialog, self.ui.scale, 1.0);
            list.color = Pal::ACCENT;
            list.text(&title, [self.ui.width / 2.0, dialog.y + dialog.height - 24.0 * self.ui.scale],
                self.ui.scale, 0.0, align::CENTER, FontKind::Default);
            if matches!(self.screen, Screen::Create { .. }) {
                list.rect(self.ui.width / 2.0 - 200.0 * self.ui.scale, dialog.y + dialog.height - 48.0 * self.ui.scale,
                    400.0 * self.ui.scale, 4.0 * self.ui.scale);
            } else {
                list.rect(dialog.x + 4.0 * self.ui.scale, dialog.y + dialog.height - 48.0 * self.ui.scale,
                    dialog.width - 8.0 * self.ui.scale, 3.0 * self.ui.scale);
            }
        } else {
            self.ui.frame(list, &title, styles);
        }
        let s = self.ui.scale;
        match &self.screen {
            Screen::Library => {
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code("zoom").unwrap(),
                    [32.0 * s, self.ui.height - 86.0 * s],
                );
                let editor = self.search_editor.as_mut().unwrap();
                editor.message_text = Some(bundle.resolve("@schematic.search").to_owned());
                editor.draw(list, metrics, 1.0);
                list.color = WHITE;
                list.text(
                    bundle.resolve("@schematic.tags"),
                    [20.0 * s, self.ui.height - 137.0 * s],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                let visible = self.library_rows(catalog.schematics, 0.0);
                let pane = self.pane();
                let [mx, my] = self.ui.pointer;
                let title_height = (metrics.line_height(FontKind::Outline, s) + 2.0 * s).round();
                list.push_clip(pane.rect());
                for (position, index) in visible.iter().copied().enumerate() {
                    let card = self.card(position, visible.len());
                    if card.y >= pane.y + pane.height || card.y + card.height <= pane.y {
                        continue;
                    }
                    list.color = WHITE;
                    list.nine_patch("pane", card.rect(), s);
                    let schematic = catalog.schematics[index].borrow();
                    let image = Bounds::new(card.x, card.y, card.width, card.width);
                    SchematicImage::default().draw(
                        list,
                        &schematic,
                        image,
                        s,
                        pane.contains(mx, my) && card.contains(mx, my),
                        render_preview,
                    );
                    // The source passes Scl.scl(192) to Cell.maxWidth, which scales its argument.
                    let title_width = (image.width - 8.0 * s).min(192.0 * s * s);
                    let title = Bounds::new(
                        image.x + ((image.width - title_width) / 2.0).round(),
                        image.y + image.height - (4.0 * s).round() - title_height,
                        title_width.round(),
                        title_height,
                    );
                    styles.drawables["black3"].draw(list, title, s, 1.0);
                    list.color = WHITE;
                    list.text(
                        ellipsis(label_text(&schematic.name(), bundle), title.width - 2.0 * s, metrics, s),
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
                &catalog.schematics[*index].borrow(),
                context,
                details,
                bundle,
                styles,
                metrics,
                render_preview,
            ),
            Screen::Edit { .. } => {
                for (key, multiline) in [
                    ("@name", false),
                    ("@editor.description", true),
                ] {
                    let bounds = self.edit_field(multiline);
                    list.color = WHITE;
                    list.text(
                        bundle.resolve(key),
                        [bounds.x - 8.0 * s, bounds.y + bounds.height / 2.0],
                        s,
                        0.0,
                        align::RIGHT,
                        FontKind::Default,
                    );
                    if multiline {
                        self.description_editor.as_mut().unwrap().draw(list, metrics, 1.0);
                    } else {
                        self.name_editor.as_mut().unwrap().draw(list, metrics, 1.0);
                    }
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
            Screen::Create { .. } => {
                let bounds = self.capture_field();
                list.color = WHITE;
                list.text(bundle.resolve("@name"), [self.ui.width / 2.0, bounds.y + bounds.height + 18.0 * s],
                    s, 0.0, align::CENTER, FontKind::Default);
                self.name_editor.as_mut().unwrap().draw(list, metrics, 1.0);
            }
            Screen::ReplaceCaptured => {
                list.color = WHITE;
                list.text_wrapped(bundle.resolve("@schematic.replace"),
                    [self.ui.width / 2.0, self.ui.height / 2.0], 500.0 * s,
                    s, align::CENTER, FontKind::Default);
            }
            Screen::Delete(index) => {
                list.color = Color::LIGHT_GRAY;
                list.text_wrapped(
                    bundle.resolve("@schematic.delete.confirm"),
                    [self.ui.width / 2.0, self.ui.height / 2.0 + 35.0 * s],
                    self.pane().width,
                    s,
                    align::CENTER,
                    FontKind::Default,
                );
                list.color = Pal::ACCENT;
                list.text(
                    catalog.schematics[*index].borrow().name(),
                    [self.ui.width / 2.0, self.ui.height / 2.0 - 12.0 * s],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            _ => {}
        }
        let controls = self.controls(catalog, context, metrics, bundle);
        let share = matches!(self.screen, Screen::Import | Screen::Export(_));
        if share {
            // The Back button belongs to the footer; only the share rows use
            // the Tex.button table and Styles.flatt.
            let height = (controls.len() - 1) as f32 * 60.0 * s;
            list.color = WHITE;
            list.nine_patch("button", [
                self.ui.width / 2.0 - 140.0 * s, (self.ui.height - height) / 2.0,
                280.0 * s, height,
            ], s);
        }
        for control in &controls {
            if matches!(control.hit, Hit::Field(_) | Hit::Select(_)) {
                continue;
            }
            if control.clipped {
                list.push_clip(self.control_clip(control, metrics, bundle).rect());
            }
            if matches!(
                control.hit,
                Hit::Info(_) | Hit::Export(_) | Hit::Edit(_) | Hit::Delete(_) | Hit::ViewListing(_)
            ) && matches!(self.screen, Screen::Library)
            {
                list.color = if control
                    .bounds
                    .contains(self.ui.pointer[0], self.ui.pointer[1])
                {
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
            } else if share && control.hit != Hit::Back {
                let state = if self.pressed.as_ref() == Some(&control.hit) {
                    "down"
                } else if control.bounds.contains(self.ui.pointer[0], self.ui.pointer[1]) {
                    "over"
                } else {
                    "up"
                };
                styles.get("flatt").drawable(state).unwrap().draw(list, control.bounds, s, 1.0);
                self.ui.button_content(list, control.bounds, &control.label, control.icon, control.enabled);
            } else if matches!(control.hit, Hit::RemoveLabel(..)) {
                list.color = WHITE;
                list.nine_patch("button", control.bounds.rect(), s);
                list.text(
                    &control.label,
                    [
                        control.bounds.x + 8.0 * s,
                        control.bounds.y + control.bounds.height / 2.0,
                    ],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                let cancel = Bounds::new(
                    control.bounds.x + control.bounds.width - 42.0 * s,
                    control.bounds.y,
                    42.0 * s,
                    control.bounds.height,
                );
                list.color = if cancel.contains(self.ui.pointer[0], self.ui.pointer[1]) {
                    Pal::ACCENT
                } else {
                    WHITE
                };
                let icon = control.icon.unwrap();
                crate::ui::icon_draw::centered_font(
                    list,
                    icon_code(icon).unwrap(),
                    crate::ui::fonts::icon_font(icon),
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
        if self.tags.shown() {
            list.z += 1.0;
            self.tags
                .draw(list, catalog, &self.ui, metrics, bundle, styles);
        } else if let Some(control) = controls.iter().find(|control| {
            !control.tooltip.is_empty()
                && control
                    .bounds
                    .contains(self.ui.pointer[0], self.ui.pointer[1])
                && (!control.clipped
                    || self
                        .control_clip(control, metrics, bundle)
                        .contains(self.ui.pointer[0], self.ui.pointer[1]))
        }) {
            self.ui.tooltip(list, &control.tooltip, metrics);
        }
        list.reset();
    }
    fn draw_info(
        &mut self,
        list: &mut DrawList,
        schematic: &Schematic,
        context: SchematicContext,
        details: &SchematicDetails<'_>,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        render_preview: &mut impl FnMut(&Schematic, &mut DrawList, Bounds),
    ) {
        let s = self.ui.scale;
        let pane = self.pane();
        let line_height = metrics.line_height(FontKind::Default, s);
        let summary = bundle.format(
            "schematic.info",
            &[
                &schematic.width.to_string(),
                &schematic.height.to_string(),
                &schematic.tiles.len().to_string(),
            ],
        );
        let tags = bundle.resolve("@schematic.tags");
        let title_width = metrics.width(tags, FontKind::Default, s) + 4.0 * s;
        let tag_height = (42.0 * s).max(line_height);
        let header_height = (line_height + tag_height + 12.0 * s).round();
        let max_size = 800.0 * s;
        let [pref_width, pref_height] = SchematicRenderer::size(schematic);
        // Image has zero minimum size. Its height keeps the scaled drawable's
        // preferred height in the vertical pane, even when the column narrows.
        let preview_height = (pref_height as f32 * s).min(max_size).round();
        let requirements = schematic
            .requirements(details.blocks, details.items)
            .to_seq(|id| details.items.current_ref(id));
        // SchematicsDialog uses four image/label pairs per row. Arc Table
        // sizes each column to its widest label, including live shortages.
        let icon_size = 32.0 * s;
        let row_height = icon_size.max(line_height);
        let mut columns = [0.0_f32; 4];
        let mut cells = Vec::with_capacity(requirements.len());
        for (index, stack) in requirements.iter().enumerate() {
            let stack = stack.borrow();
            let item = details.items.resolve(stack.item.as_ref().unwrap());
            let text = match details.core_items {
                Some(items)
                    if !context.menu
                        && !details.infinite_resources
                        && !items.has_amount(item.id(), stack.amount) =>
                {
                    format!(
                        "[scarlet]{}[lightgray]/{}",
                        items.get(item.id()).min(stack.amount),
                        stack.amount
                    )
                }
                _ => format!("[lightgray]{}", stack.amount),
            };
            let width = icon_size + 2.0 * s + metrics.width(&text, FontKind::Default, s) + 4.0 * s;
            columns[index % 4] = columns[index % 4].max(width);
            cells.push((item.ui_icon.as_ref().unwrap(), text));
        }
        let material_width = columns.iter().sum::<f32>();
        let material_height = cells.len().div_ceil(4) as f32 * row_height + 12.0 * s;
        let power_icon = self.info.power_icon_size;
        let mut power = Vec::new();
        let mut power_width = 0.0;
        for (amount, color, sign) in [
            (schematic.power_production(details.power_production) * 60.0, Pal::POWER_LIGHT, "+"),
            (schematic.power_consumption(details.blocks) * 60.0, Pal::REMOVE, "-"),
        ] {
            if amount.abs() <= 0.000001 {
                continue;
            }
            let text = format!("{sign}{}", auto_fixed(amount, 2));
            let width = power_icon + 3.0 * s + metrics.width(&text, FontKind::Default, s);
            if !power.is_empty() {
                power_width += 15.0 * s;
            }
            power_width += width;
            power.push((text, color, width));
        }
        let power_height = if power.is_empty() { 0.0 } else { line_height.max(power_icon) };
        let min_width = metrics.width(&summary, FontKind::Default, s)
            .max(title_width + 54.0 * s)
            .max(material_width + 12.0 * s)
            .max(power_width);
        let description = schematic.description();
        let description_width = |width: f32| (500.0 * s).min(width.max(min_width) - 16.0 * s);
        let height = self.info.layout(pane, |width| {
            let mut height = header_height + preview_height + material_height + power_height;
            if !description.is_empty() {
                height += 20.0 * s + metrics.wrapped_height(
                    &description, FontKind::Default, s, description_width(width),
                );
            }
            height
        });
        let label_width = self.label_width(schematic, metrics, bundle);
        let scroll = &self.info.scroll;
        let viewport = pane_bounds(pane, scroll.widget_area);
        let center = viewport.x + viewport.width / 2.0;
        let width = viewport.width.max(min_width);
        // p.add(inner).growX() centers short content vertically.
        let top = pane.y + scroll.widget_position()[1] + (scroll.widget_size[1] + height) / 2.0;
        // buildTags uses fillX, not expandX. Center the occupied columns and
        // leave the add button outside the horizontal label pane.
        let tag_width = (title_width + label_width + 46.0 * s).min(width - 12.0 * s);
        let tag_left = center - tag_width / 2.0;
        let tag_y = top - line_height - 6.0 * s - tag_height / 2.0;
        self.info.labels = Bounds::new(
            tag_left + title_width, tag_y - 21.0 * s, tag_width - title_width, 42.0 * s,
        );
        self.info.label_scroll = self.info.label_scroll
            .min((label_width - self.info.labels.width + 46.0 * s).max(0.0));

        list.push_clip(viewport.rect());
        list.color = Color::LIGHT_GRAY;
        list.text(summary, [center, top - line_height / 2.0], s, 0.0, align::CENTER, FontKind::Default);
        list.color = WHITE;
        list.text(tags, [tag_left, tag_y], s, 0.0, align::LEFT, FontKind::Default);
        let preview_width = (pref_width as f32 * s).min(max_size).min(width);
        let image = Bounds::new(
            viewport.x + ((viewport.width - preview_width) / 2.0).round(),
            top - header_height - preview_height,
            preview_width.round(),
            preview_height,
        );
        SchematicImage::default().draw(list, schematic, image, s, false, render_preview);
        let left = center - material_width / 2.0;
        let mut y = image.y - 6.0 * s;
        list.color = WHITE;
        for row in cells.chunks(4) {
            let mut x = left;
            let center_y = y - row_height / 2.0;
            for ((icon, text), width) in row.iter().zip(columns) {
                list.sprite(&icon.name, x + icon_size / 2.0, center_y, icon_size, icon_size, 0.0);
                list.text(
                    text.as_str(),
                    [x + icon_size + 2.0 * s, center_y],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                x += width;
            }
            y -= row_height;
        }
        y -= 6.0 * s;
        let mut x = center - power_width / 2.0;
        for (text, color, width) in power {
            let center_y = y - power_height / 2.0;
            list.color = color;
            crate::ui::icon_draw::centered_font(
                list, icon_code("powerSmall").unwrap(), FontKind::Default,
                [x + power_icon / 2.0, center_y],
            );
            list.text(text, [x + power_icon + 3.0 * s, center_y], s, 0.0, align::LEFT, FontKind::Default);
            x += width + 15.0 * s;
        }
        y -= power_height;
        if !description.is_empty() {
            y -= 20.0 * s;
            let width = description_width(viewport.width);
            list.color = Color::LIGHT_GRAY;
            list.text_wrapped(
                description,
                [center - width / 2.0, y],
                width,
                s,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
        }
        list.pop_clip();
        if scroll.scroll[1] {
            let style = styles.get("defaultPane");
            for (key, rect) in [("vScroll", scroll.v_scroll_bounds), ("vScrollKnob", scroll.v_knob_bounds)] {
                style.drawable(key).unwrap().draw(list, pane_bounds(pane, rect), s, scroll.draw_alpha());
            }
        }
    }
}

fn intersection(a: Bounds, b: Bounds) -> Bounds {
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

fn ellipsis(text: &str, width: f32, metrics: &impl TextMetrics, scale: f32) -> String {
    if metrics.width(text, FontKind::Outline, scale) <= width {
        return text.into();
    }
    let mut end = text.len();
    while end > 0 {
        end = text[..end].char_indices().next_back().unwrap().0;
        let result = format!("{}...", &text[..end]);
        if metrics.width(&result, FontKind::Outline, scale) <= width {
            return result;
        }
    }
    "...".into()
}
