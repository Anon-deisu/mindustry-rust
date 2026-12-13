// Source: core/src/mindustry/logic/LogicDialog.java
// Source: core/src/mindustry/logic/GlobalVarsDialog.java
mod add_dialog;
pub mod content_picker;
mod pane;

use content_picker::{ContentPicker, ContentPickerKind};
use pane::LogicPane;
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        scene::ui::text_field::{
            TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle,
            TextModifiers,
        },
    },
    core::World,
    entities::UnitWorld,
    game::Rules,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    io::type_io::Object,
    logic::{
        AssembleError, LParser, LVar, LogicObject, ParseError, VarRef,
        logic_op::{java_double_string, java_round},
    },
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, lerp_color},
        fonts::icon_code,
        icon_draw,
        logic::{
            CanvasAction, LCanvas,
            global_entries::{self, GlobalEntry},
            statement_editor,
        },
        menu_builder::MenuAssetSource,
    },
    world::BuildingRef,
    world::blocks::logic::{
        LogicBlock,
        runtime::{LogicRuntime, LogicState},
    },
};
use std::collections::BTreeMap;
use std::io;

#[derive(Clone, Debug, PartialEq)]
pub enum LogicDialogAction {
    Apply,
    SelectEffect(crate::ui::logic::StatementId),
    SelectContent(crate::ui::logic::StatementId),
    CopyClipboard(String),
    LoadClipboard,
    SetTag(String),
    /// Opening captures the current executor variables before updating pause.
    VariablesShown(bool),
    TextField(Vec<TextFieldCommand>),
    TextError(String),
}

#[derive(Debug)]
pub enum LogicDialogError {
    Compression(io::Error),
    Assemble(AssembleError),
}
impl std::fmt::Display for LogicDialogError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Compression(error) => error.fmt(output),
            Self::Assemble(error) => error.fmt(output),
        }
    }
}
impl std::error::Error for LogicDialogError {}
impl From<io::Error> for LogicDialogError {
    fn from(error: io::Error) -> Self {
        Self::Compression(error)
    }
}
impl From<AssembleError> for LogicDialogError {
    fn from(error: AssembleError) -> Self {
        Self::Assemble(error)
    }
}

#[derive(Clone, Debug)]
pub struct VariableRow {
    pub name: String,
    pub value: String,
    pub type_name: &'static str,
    pub type_color: Color,
    pub changed_ticks: f32,
}

enum Page {
    Canvas,
    Edit,
    Clear,
    Add { position: usize },
    Variables { globals: bool },
    Rename,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Cancel,
    Edit,
    Variables,
    Add,
    Clear,
    ConfirmClear,
    Copy,
    Paste,
    Restart,
    Rename,
    ConfirmName,
    Globals,
    Instruction(&'static str),
    Text,
}

enum ClipboardState {
    Empty,
    Text,
    ReadError,
}

pub struct LogicDialog {
    pub shown: bool,
    pub canvas: LCanvas,
    pub processor: Option<EntityId>,
    pub logic_unit_control: bool,
    clipboard: ClipboardState,
    pub variables: Vec<VariableRow>,
    pub globals: Vec<GlobalEntry>,
    pub tag: String,
    pub in_editor: bool,
    pub in_menu: bool,
    pub mobile: bool,
    /// Captured LogicBuild.showEditDialog(forceEditor) submission policy.
    pub force_editor_submission: bool,
    color_picker: super::color_picker::ColorPicker,
    content_picker: ContentPicker,
    content_statement: Option<crate::ui::logic::StatementId>,
    global_source: Option<crate::logic::global_vars::VarEntriesRef>,
    color_statement: Option<crate::ui::logic::StatementId>,
    processor_ref: Option<BuildingRef>,
    executor_vars: Vec<VarRef>,
    original: String,
    force_restart: bool,
    has_executor: bool,
    /// The processor's variables pane stays open underneath GlobalVarsDialog.
    covered_variables: Option<LogicPane>,
    pane: LogicPane,
    catalog: Option<add_dialog::Catalog>,
    variable_counter: f32,
    search_editor: Option<TextField>,
    name_editor: Option<TextField>,
    field_style: TextFieldStyle,
    pane_padding: [f32; 4],
    button_padding: [f32; 4],
    window_padding: [f32; 4],
    icon_sizes: BTreeMap<&'static str, f32>,
    page: Page,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    closing_ticks: f32,
}
impl Default for LogicDialog {
    fn default() -> Self {
        Self {
            shown: false,
            canvas: LCanvas::default(),
            processor: None,
            logic_unit_control: true,
            clipboard: ClipboardState::Empty,
            variables: Vec::new(),
            globals: Vec::new(),
            tag: String::new(),
            in_editor: false,
            in_menu: false,
            mobile: false,
            force_editor_submission: false,
            color_picker: Default::default(),
            content_picker: Default::default(),
            content_statement: None,
            global_source: None,
            color_statement: None,
            processor_ref: None,
            executor_vars: Vec::new(),
            original: String::new(),
            force_restart: false,
            has_executor: false,
            covered_variables: None,
            pane: LogicPane::default(),
            catalog: None,
            variable_counter: 0.0,
            search_editor: None,
            name_editor: None,
            field_style: TextFieldStyle::default(),
            pane_padding: [0.0; 4],
            button_padding: [0.0; 4],
            window_padding: [0.0; 4],
            icon_sizes: BTreeMap::new(),
            page: Page::Canvas,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            closing_ticks: 0.0,
        }
    }
}
impl LogicDialog {
    /// UI.showConfirm creates a BaseDialog. UI.showTextInput uses a plain Dialog.
    pub(crate) fn base_dialog_visibility(&self) -> [bool; 7] {
        [self.shown, self.shown && matches!(self.page, Page::Edit),
            self.shown && matches!(self.page, Page::Add { .. }),
            self.shown && self.showing_variables(),
            self.shown && matches!(self.page, Page::Variables { globals: true, .. }),
            self.color_picker.shown,
            self.shown && matches!(self.page, Page::Clear)]
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.canvas.cancel_native_repeat(field_id);
        self.color_picker.cancel_native_repeat(field_id);
        for field in [&mut self.search_editor, &mut self.name_editor].into_iter().flatten() { field.cancel_native_repeat(field_id); }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.content_picker.shown { return None; }
        if self.color_picker.shown { return self.color_picker.focused_text_field_id(); }
        match &self.page {
            Page::Canvas => self.canvas.focused_text_field_id(),
            Page::Add { .. } => self.search_editor.as_ref()
                .filter(|field| field.focused()).map(TextField::instance_id),
            Page::Rename => self.name_editor.as_ref()
                .filter(|field| field.focused()).map(TextField::instance_id),
            _ => None,
        }
    }

    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.pane_padding = assets.drawable_padding("pane");
        self.button_padding = assets.drawable_padding("button");
        let window_padding = assets.drawable_padding("window-empty");
        if self.window_padding != window_padding {
            self.window_padding = window_padding;
            self.layout_canvas();
        }
        self.pane.set_style(assets, self.scale);
        if let Some(variables) = &mut self.covered_variables {
            variables.set_style(assets, self.scale);
        }
        self.content_picker.set_style(assets);
        self.icon_sizes = [
            "left", "edit", "menu", "add", "cancel", "copy", "download", "refresh", "list", "zoom", "ok",
        ].into_iter().map(|name| {
            (name, assets.glyph_min_size(icon_code(name).unwrap(), FontKind::Icon))
        }).collect();
        self.canvas.set_text_style(TextFieldStyle::from_style(
            styles.get("nodeField"),
            assets,
            self.scale,
        ));
        self.field_style =
            TextFieldStyle::from_style(styles.get("defaultField"), assets, self.scale);
    }
    pub fn prepare(&mut self, metrics: &impl TextMetrics) {
        self.canvas.prepare(metrics);
        self.prepare_dialog_editor(metrics);
        if let Some(statement) = self.content_statement {
            self.content_picker.set_anchor(self.canvas.content_selection_bounds(statement));
        }
    }
    fn prepare_dialog_editor(&mut self, metrics: &impl TextMetrics) {
        let name_bounds = self.name_bounds(metrics);
        let editor = match self.page {
            Page::Add { .. } => self.search_editor.get_or_insert_with(|| {
                let mut editor = TextField::new("", metrics);
                editor.mobile = self.mobile;
                editor.set_focused(!self.mobile);
                editor
            }),
            Page::Rename => self.name_editor.get_or_insert_with(|| {
                let mut editor = TextField::new(&self.tag, metrics);
                editor.max_length = LogicBlock::MAX_NAME_LENGTH;
                editor.set_cursor_position(editor.text_utf16().len());
                editor.set_focused(true);
                editor
            }),
            _ => return,
        };
        editor.scale = self.scale;
        editor.style = self.field_style.clone();
        if matches!(self.page, Page::Rename) {
            editor.set_bounds(name_bounds, metrics);
        }
        editor.prepare(metrics);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.color_picker.resize(width, height, scale);
        self.content_picker.resize(width, height, scale);
        if matches!(self.page, Page::Variables { globals: true, .. }) {
            self.refresh_global_entries();
            self.pane = self.pane.fresh();
        }
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.layout_canvas();
    }
    fn layout_canvas(&mut self) {
        let [left, right, top, bottom] = self.window_padding.map(|padding| (padding + 3.0) * self.scale);
        let bottom = bottom + (6.0 + if self.portrait() { 140.0 } else { 70.0 }) * self.scale;
        self.canvas.resize(
            Bounds::new(left, bottom, self.width - left - right, self.height - top - bottom),
            [self.width, self.height],
            self.scale,
        );
        if let Some(statement) = self.content_statement {
            self.content_picker.set_anchor(self.canvas.content_selection_bounds(statement));
        }
    }
    pub fn show(&mut self, code: &str, privileged: bool) -> Result<(), ParseError> {
        self.force_editor_submission = false;
        let result = self.show_parsed(code, privileged, LParser::new(code, privileged));
        self.processor = None;
        self.processor_ref = None;
        self.executor_vars.clear();
        self.has_executor = false;
        self.variables.clear();
        result
    }
    fn show_parsed(
        &mut self,
        code: &str,
        privileged: bool,
        parser: LParser,
    ) -> Result<(), ParseError> {
        self.canvas.privileged = privileged;
        self.canvas.scroll = 0.0;
        let result = self.canvas.load_parser(parser);
        // LogicDialog.show logs the original parse error, then loads an empty
        // canvas and still shows the dialog. The returned error is for logging.
        if result.is_err() {
            self.canvas.clear_statements();
        }
        self.content_picker.hide();
        self.content_statement = None;
        self.original = code.into();
        self.force_restart = false;
        self.page = Page::Canvas;
        self.catalog = None;
        self.covered_variables = None;
        self.pressed = None;
        self.closing_ticks = 0.0;
        self.shown = true;
        result
    }
    pub fn show_processor(&mut self, reference: BuildingRef, world: &World, units: &crate::entities::UnitWorld) -> Result<(), ParseError> {
        self.force_editor_submission = false;
        let LogicState::Processor(processor) = super::building_view::logic_state(world, units, &reference) else {
            unreachable!()
        };
        let privileged = world.resolve_block(&world.resolve_building_ref(units, &reference, None).block).privileged;
        self.refresh_permanent_statuses(units);
        let mut parser = LParser::new(&processor.code, privileged);
        parser.status_names = world
            .processors
            .globals
            .vars
            .keys()
            .filter_map(|s| s.strip_prefix("@status-").map(str::to_owned))
            .collect();
        let result = self.show_parsed(&processor.code, privileged, parser);
        self.processor = Some(reference.current_id());
        self.processor_ref = Some(reference);
        self.executor_vars.clear();
        self.variables.clear();
        self.has_executor = !processor.executor.vars.is_empty();
        self.tag = processor.tag.clone().unwrap_or_default();
        self.logic_unit_control = world.processors.rules.borrow().logic_unit_control;
        self.canvas.logic_unit_build = world.processors.rules.borrow().logic_unit_build;
        self.canvas.logic_unit_deconstruct = world.processors.rules.borrow().logic_unit_deconstruct;
        self.global_source = Some(world.processors.globals.get_entries());
        self.refresh_global_entries();
        result
    }

    /// LogicDialog's load button checks the clipboard only while the edit menu is open.
    pub fn update_clipboard(
        &mut self,
        read: impl FnOnce() -> io::Result<Option<String>>,
    ) -> Option<io::Error> {
        if !self.shown || !matches!(self.page, Page::Edit) {
            self.clipboard = ClipboardState::Empty;
            return None;
        }
        match read() {
            Ok(Some(_)) => self.clipboard = ClipboardState::Text,
            Ok(None) => self.clipboard = ClipboardState::Empty,
            Err(error) => {
                // Report once per failed read interval so the user can dismiss
                // the error and still copy the current program.
                let notify = !matches!(self.clipboard, ClipboardState::ReadError);
                self.clipboard = ClipboardState::ReadError;
                return notify.then_some(error);
            }
        }
        None
    }

    pub fn clipboard_loaded(&mut self, text: &str) -> Result<(), ParseError> {
        self.canvas.load(text)?;
        self.page = Page::Canvas;
        Ok(())
    }
    pub fn edited_code(&self) -> Option<String> {
        let code = self.canvas.save();
        (self.force_restart || code != self.original).then_some(code)
    }
    pub fn processor_reference(&self) -> Option<&BuildingRef> {
        self.processor_ref.as_ref()
    }
    /// Source BaseDialog.hide runs before LogicDialog's hidden consumer.
    pub fn begin_hidden(&mut self) {
        self.content_picker.hide();
        self.content_statement = None;
        self.canvas.clear_tooltips();
        self.catalog = None;
        self.shown = false;
    }
    /// The network dispatcher sends this exact Building configuration. Links
    /// are read at submission time, so editing code does not restore stale links.
    pub fn pending_configuration(&self, world: &World) -> io::Result<Option<(EntityId, Object)>> {
        self.canvas
            .validate_text()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let Some(code) = self.edited_code() else {
            return Ok(None);
        };
        let reference = self.processor_ref.as_ref().unwrap();
        let id = reference.current_id();
        let building = world
            .buildings
            .get(&id)
            .filter(|building| building.reference == *reference)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Edited logic processor is no longer in the world",
                )
            })?;
        let LogicState::Processor(processor) = &world.processors.states[&id] else {
            unreachable!()
        };
        let links = processor.relative_connections(building);
        Ok(Some((
            id,
            Object::Bytes(LogicBlock::compress(code.as_bytes(), &links)?.into()),
        )))
    }
    pub fn pending_configuration_ref(
        &self,
        world: &World,
        units: &UnitWorld,
    ) -> io::Result<Option<(BuildingRef, Object)>> {
        self.canvas
            .validate_text()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let Some(code) = self.edited_code() else {
            return Ok(None);
        };
        let reference = self.processor_ref.as_ref().unwrap();
        let links = LogicRuntime::processor_links_for_reference(world, units, reference);
        Ok(Some((
            reference.clone(),
            Object::Bytes(LogicBlock::compress(code.as_bytes(), &links)?.into()),
        )))
    }
    pub fn apply_to_processor(
        &mut self,
        world: &mut World,
        rules: &Rules,
        playtesting: bool,
    ) -> Result<bool, LogicDialogError> {
        self.begin_hidden();
        let changed = if let Some((id, configuration)) = self.pending_configuration(world)? {
            LogicRuntime::configure(id, &configuration, world, rules, playtesting)?
        } else {
            false
        };
        self.applied();
        Ok(changed)
    }
    /// Called after the real runtime/configuration consumer accepts the edit.
    pub fn applied(&mut self) {
        self.original = self.canvas.save();
        self.force_restart = false;
        self.shown = false;
    }
    pub fn show_add_dialog(&mut self, position: usize) {
        self.pressed = None;
        self.canvas.cancel_press();
        self.search_editor = None;
        self.catalog = None;
        self.pane = self.pane.fresh();
        self.page = Page::Add { position };
    }
    /// LogicDialog constructs each inspector from the executor's current vars.
    /// Rows retain those actual LVars until this inspector is closed, including
    /// if another configuration replaces the executor array while it is open.
    pub fn show_variables(&mut self, world: &World, units: &UnitWorld) {
        self.global_source = Some(world.processors.globals.get_entries());
        self.refresh_global_entries();
        self.executor_vars.clear();
        self.has_executor = false;
        if let Some(reference) = &self.processor_ref {
            let LogicState::Processor(processor) = super::building_view::logic_state(world, units, reference) else {
                unreachable!()
            };
            self.has_executor = !processor.executor.vars.is_empty();
            if self.should_show_variables() {
                self.executor_vars.extend(processor.executor.vars.iter()
                    .filter(|variable| !variable.borrow().constant).cloned());
            }
        }
        // The label's initial act(1f) sets the value without flashing.
        self.variables = self.executor_vars.iter().map(|variable| {
            let variable = variable.borrow();
            VariableRow {
                name: variable.name.clone(),
                value: variable_text(&variable, world, units),
                type_name: type_name(&variable),
                type_color: type_color(&variable),
                changed_ticks: 0.0,
            }
        }).collect();
        self.variable_counter = 0.0;
        self.covered_variables = None;
        self.pane = self.pane.fresh();
        self.page = Page::Variables {
            globals: !self.should_show_variables(),
        };
    }
    pub fn should_show_variables(&self) -> bool {
        self.has_executor && !self.in_menu
    }
    pub fn showing_variables(&self) -> bool {
        matches!(self.page, Page::Variables { globals: false, .. })
            || self.covered_variables.is_some()
                && matches!(self.page, Page::Variables { globals: true, .. })
    }
    pub fn update(&mut self, delta_ticks: f32) {
        self.closing_ticks = (self.closing_ticks - delta_ticks).max(0.0);
        self.canvas.update(delta_ticks);
        self.content_picker.update(delta_ticks);
        if self.has_pane() {
            self.pane.update(delta_ticks);
        }
        if let Some(variables) = &mut self.covered_variables {
            variables.update(delta_ticks);
        }
    }
    pub fn set_pointer(&mut self, pointer: [f32; 2]) {
        self.pointer = pointer;
        self.canvas.set_pointer(pointer);
    }

    // Arc Dialog.ignoreTouchDown spans Mindustry UI's 0.1 second hide action.
    pub fn dialog_closing(&mut self) {
        self.closing_ticks = 0.1 * 60.0;
        self.pressed = None;
        self.canvas.cancel_press();
    }
    pub fn set_global_entries(&mut self, entries: Vec<GlobalEntry>) {
        self.global_source = None;
        self.globals = entries;
    }
    fn refresh_global_entries(&mut self) {
        if let Some(source) = &self.global_source {
            self.globals = global_entries::entries_view(source);
        }
    }
    pub fn show_content_picker(
        &mut self, statement: crate::ui::logic::StatementId,
        context: &super::database_context::DatabaseContext<'_>, bundle: &Bundle,
    ) {
        let kind = match self.canvas.statement(statement).statement.opcode.as_str() {
            "sensor" => ContentPickerKind::Sensor,
            "setprop" => ContentPickerKind::SetProp,
            "ubind" => ContentPickerKind::UnitBind,
            "status" => ContentPickerKind::ApplyStatus,
            _ => unreachable!(),
        };
        self.content_statement = Some(statement);
        self.canvas.clear_tooltips();
        self.content_picker.show(kind, self.canvas.content_tab(statement),
            self.canvas.content_selection_bounds(statement), context, bundle,
            self.canvas.localized, self.canvas.privileged);
    }
    pub fn tooltip_targets(
        &mut self, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics,
    ) -> Vec<crate::arc::scene::ui::tooltip::TooltipTarget> {
        if self.shown && matches!(self.page, Page::Add { .. }) {
            self.canvas.clear_tooltips();
            self.prepare_dialog_editor(metrics);
            self.layout_page(bundle, metrics);
            return self.catalog.as_mut().unwrap().tooltip_targets(self.pane.viewport(), bundle, styles);
        }
        if !self.shown || self.color_picker.shown || !matches!(self.page, Page::Canvas) {
            self.canvas.clear_tooltips();
            return Vec::new();
        }
        if self.content_picker.shown {
            self.canvas.clear_tooltips();
            self.content_picker.tooltip_targets(bundle, styles)
        } else {
            self.canvas.tooltip_targets(bundle, styles, metrics)
        }
    }

    fn refresh_permanent_statuses(&mut self, units: &UnitWorld) {
        self.canvas.permanent_statuses = units.status_effects.active()
            .filter(|status| status.permanent)
            .map(|status| status.name.clone())
            .collect();
    }

    /// No editor-side execution is performed. The rows reference the same
    /// processor variables the running world's LExecutor owns.
    pub fn refresh_world_variables(&mut self, world: &World, units: &UnitWorld, delta_ticks: f32) {
        self.refresh_permanent_statuses(units);
        let rules = world.processors.rules.borrow();
        self.logic_unit_control = rules.logic_unit_control;
        self.canvas.logic_unit_build = rules.logic_unit_build;
        self.canvas.logic_unit_deconstruct = rules.logic_unit_deconstruct;
        // The toolbar predicate follows the live executor without replacing
        // the LVars retained by an already-open inspector.
        if let Some(reference) = &self.processor_ref {
            let LogicState::Processor(processor) = super::building_view::logic_state(world, units, reference) else {
                unreachable!()
            };
            self.has_executor = !processor.executor.vars.is_empty();
        }
        if !self.showing_variables() {
            return;
        }
        self.variable_counter += delta_ticks;
        let refresh_value = self.variable_counter >= 15.0;
        if refresh_value {
            self.variable_counter = 0.0;
        }
        for (row, variable) in self.variables.iter_mut().zip(&self.executor_vars) {
            let variable = variable.borrow();
            // Only the value label has the 15-tick interval. Both type images
            // and the type label follow the same LVar on every act.
            row.type_name = type_name(&variable);
            row.type_color = type_color(&variable);
            row.changed_ticks = (row.changed_ticks - delta_ticks).max(0.0);
            if refresh_value {
                let text = variable_text(&variable, world, units);
                if text != row.value {
                    row.value = text;
                    row.changed_ticks = 0.2 * 60.0;
                }
            }
        }
    }

    fn portrait(&self) -> bool {
        self.width < self.height
    }
    fn toolbar(&self, index: usize) -> Bounds {
        let columns = if self.portrait() { 2 } else { 4 };
        let s = self.scale;
        Bounds::new(
            self.width / 2.0 + ((index % columns) as f32 * 166.0 - columns as f32 * 83.0 + 3.0) * s,
            (self.window_padding[3] + 6.0 + if self.portrait() {
                (1 - index / 2) as f32 * 70.0
            } else { 0.0 }) * s,
            160.0 * s, 64.0 * s,
        )
    }
    fn footer(&self) -> Bounds {
        if matches!(self.page, Page::Variables { globals: false }) {
            self.variables_footer(0)
        } else {
            Bounds::new(self.width / 2.0 - 105.0 * self.scale,
                (self.window_padding[3] + 6.0) * self.scale,
                210.0 * self.scale, 64.0 * self.scale)
        }
    }
    fn variables_footer(&self, index: usize) -> Bounds {
        Bounds::new(
            self.width / 2.0 + (index as f32 * 216.0 - 213.0) * self.scale,
            (self.window_padding[3] + 6.0) * self.scale,
            210.0 * self.scale, 64.0 * self.scale,
        )
    }
    fn has_pane(&self) -> bool {
        matches!(self.page, Page::Edit | Page::Add { .. } | Page::Variables { .. })
    }
    fn layout_page(&mut self, bundle: &Bundle, metrics: &impl TextMetrics) {
        let s = self.scale;
        let [left, right, top, bottom] = self.window_padding.map(|p| p * s);
        let title = metrics.line_height(FontKind::Default, s);
        let area = Bounds::new(
            left + 6.0 * s, bottom + 82.0 * s,
            self.width - left - right - 12.0 * s,
            (self.height - top - bottom - title - 99.0 * s).max(0.0),
        );
        let [l, r, t, b] = self.button_padding;
        if self.showing_variables() {
            let width = self.variable_layout(metrics).2 + (l + r + 26.0) * s;
            let height = (self.variables.len() as f32 * 49.0 + t + b + 20.0) * s;
            let variables = match &mut self.covered_variables {
                Some(variables) => variables,
                None => &mut self.pane,
            };
            variables.pack(area, [width, height]);
        }
        match self.page {
            Page::Add { .. } => self.layout_add(area, bundle, metrics),
            Page::Edit => {
                let width = (280.0 + l + r + 20.0) * s;
                let height = (self.edit_options().len() as f32 * 60.0 + t + b + 20.0) * s;
                self.pane.pack(area, [width, height]);
            }
            Page::Variables { globals: true } => {
                let (name, description, height) = self.global_layout(bundle, metrics);
                let width = name + description + (54.0 + self.pane_padding[0] + self.pane_padding[1]) * s;
                self.pane.layout(area, [width, height], true);
            }
            _ => {}
        }
    }
    fn variable_layout(&self, metrics: &impl TextMetrics) -> (f32, f32, f32) {
        let name = self.variables.iter().map(|row| metrics.width(&format!(" {} ", row.name),
            FontKind::Outline, self.scale)).fold(0.0, f32::max);
        let kind = self.variables.iter().map(|row| metrics.width(&format!(" {} ", row.type_name),
            FontKind::Outline, self.scale)).fold(120.0 * self.scale, f32::max);
        let width = name + kind + (180.0 + self.pane_padding[0] + self.pane_padding[1]) * self.scale;
        (name, kind, width)
    }
    fn global_layout(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> (f32, f32, f32) {
        let name_width = self.globals.iter().filter(|entry| !entry.section())
            .map(|entry| metrics.width(&format!(" {} ", entry.name), FontKind::Outline, self.scale))
            .fold(0.0, f32::max);
        let description_width = (self.width * 0.9 / self.scale - 240.0).min(600.0) * self.scale;
        let height = 20.0 * self.scale + self.globals.iter().map(|entry| {
            if entry.section() {
                metrics.line_height(FontKind::Default, self.scale) + 18.0 * self.scale
            } else {
                self.global_row_height(entry, bundle, metrics, description_width) + 4.0 * self.scale
            }
        }).sum::<f32>();
        (name_width, description_width, height)
    }
    fn global_row_height(&self, entry: &GlobalEntry, bundle: &Bundle, metrics: &impl TextMetrics, width: f32) -> f32 {
        metrics.line_height(FontKind::Outline, self.scale).max(
            metrics.wrapped_height(entry.description(bundle), FontKind::Outline, self.scale, width)
                + (self.pane_padding[2] + self.pane_padding[3]) * self.scale
        )
    }
    fn menu_button(&self, index: usize) -> Bounds {
        let widget = self.pane.widget();
        let s = self.scale;
        Bounds::new(
            widget.x + (10.0 + self.button_padding[0]) * s,
            widget.y + widget.height - (10.0 + self.button_padding[2] + (index + 1) as f32 * 60.0) * s,
            280.0 * s, 60.0 * s,
        )
    }
    fn name_bounds(&self, metrics: &impl TextMetrics) -> Bounds {
        let s = self.scale;
        Bounds::new(self.width / 2.0 - 200.0 * s,
            self.height / 2.0 - metrics.line_height(FontKind::Default, s) + 2.0 * s,
            400.0 * s, 50.0 * s)
    }
    fn modal_button(&self, index: usize, bundle: &Bundle, metrics: &impl TextMetrics) -> Bounds {
        let s = self.scale;
        let (width, pad, y) = if matches!(self.page, Page::Clear) {
            let message = metrics.wrapped_height(bundle.resolve("@logic.clear.confirm"),
                FontKind::Default, s, self.confirm_width());
            let title = metrics.line_height(FontKind::Default, s);
            (200.0, 2.0, self.height / 2.0 - (title + message + 89.0 * s) / 2.0 + 5.0 * s)
        } else {
            (120.0, 4.0, self.name_bounds(metrics).y - 67.0 * s)
        };
        Bounds::new(self.width / 2.0 + if index == 0 { -(width + pad) * s } else { pad * s },
            y, width * s, 54.0 * s)
    }
    fn confirm_width(&self) -> f32 {
        if self.mobile { 400.0 * self.scale } else { 500.0 * self.scale }
    }
    fn edit_options(&self) -> Vec<(Hit, &'static str)> {
        let mut options = Vec::new();
        if self.canvas.privileged && self.processor.is_some() && !self.in_editor {
            options.push((Hit::Rename, "@editor.worldprocessors.editname"));
        }
        options.extend([
            (Hit::Clear, "@clear"),
            (Hit::Copy, "@copy.clipboard"),
            (Hit::Paste, "@load.clipboard"),
            (Hit::Restart, "@logic.restart"),
        ]);
        options
    }
    fn hit(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> Option<Hit> {
        let has = |b: Bounds| b.contains(self.pointer[0], self.pointer[1]);
        if matches!(self.page, Page::Canvas) {
            for (index, hit) in [Hit::Back, Hit::Edit, Hit::Variables, Hit::Add]
                .into_iter().enumerate()
            {
                if (hit != Hit::Add || self.canvas.can_add()) && has(self.toolbar(index)) {
                    return Some(hit);
                }
            }
        } else if self.has_pane() && has(self.footer()) {
            return Some(Hit::Back);
        }
        match &self.page {
            Page::Edit if has(self.pane.viewport()) => {
                for (index, (hit, _)) in self.edit_options().into_iter().enumerate() {
                    if (hit != Hit::Paste || matches!(self.clipboard, ClipboardState::Text))
                        && has(self.menu_button(index))
                    {
                        return Some(hit);
                    }
                }
            }
            Page::Clear | Page::Rename if has(self.modal_button(0, bundle, metrics)) => return Some(Hit::Cancel),
            Page::Clear if has(self.modal_button(1, bundle, metrics)) => return Some(Hit::ConfirmClear),
            Page::Rename if has(self.name_bounds(metrics)) => return Some(Hit::Text),
            Page::Rename if has(self.modal_button(1, bundle, metrics))
                && !self.name_editor.as_ref().unwrap().text_utf16().is_empty() => return Some(Hit::ConfirmName),
            Page::Add { .. } => {
                if has(self.search_editor.as_ref().unwrap().bounds) { return Some(Hit::Text); }
                if has(self.pane.viewport()) {
                    return self.catalog.as_ref().unwrap().instruction_at(self.pointer).map(Hit::Instruction);
                }
            }
            Page::Variables { globals: false } if has(self.variables_footer(1)) => return Some(Hit::Globals),
            _ => {}
        }
        None
    }
    fn back_action(&mut self) -> Option<LogicDialogAction> {
        match self.page {
            Page::Canvas => Some(LogicDialogAction::Apply),
            Page::Variables { globals: true, .. } => {
                self.page = match self.covered_variables.take() {
                    Some(variables) => {
                        self.pane = variables;
                        Page::Variables { globals: false }
                    }
                    None => Page::Canvas,
                };
                None
            }
            Page::Variables { globals: false, .. } => {
                self.page = Page::Canvas;
                self.executor_vars.clear();
                Some(LogicDialogAction::VariablesShown(false))
            }
            _ => {
                self.page = Page::Canvas;
                None
            }
        }
    }
    fn activate(&mut self, hit: Hit) -> Option<LogicDialogAction> {
        match hit {
            Hit::Back | Hit::Cancel => return self.back_action(),
            Hit::Edit => {
                self.pane = self.pane.fresh();
                self.page = Page::Edit;
            }
            Hit::Add => self.show_add_dialog(self.canvas.statements.len()),
            Hit::Variables => return Some(LogicDialogAction::VariablesShown(true)),
            Hit::Globals => {
                self.refresh_global_entries();
                let globals = self.pane.fresh();
                self.covered_variables = Some(std::mem::replace(&mut self.pane, globals));
                self.page = Page::Variables { globals: true };
            }
            Hit::Clear => self.page = Page::Clear,
            Hit::ConfirmClear => {
                self.canvas.clear_statements();
                self.page = Page::Canvas;
            }
            Hit::Copy => {
                if let Err(error) = self.canvas.validate_text() {
                    return Some(LogicDialogAction::TextError(error.to_string()));
                }
                self.page = Page::Canvas;
                return Some(LogicDialogAction::CopyClipboard(self.canvas.save()));
            }
            Hit::Paste => {
                self.page = Page::Canvas;
                return Some(LogicDialogAction::LoadClipboard);
            }
            Hit::Restart => {
                self.force_restart = true;
                self.page = Page::Canvas;
                return Some(LogicDialogAction::Apply);
            }
            Hit::Rename => {
                self.page = Page::Rename;
                self.name_editor = None;
            }
            Hit::ConfirmName => {
                let name = match self.name_editor.as_ref().unwrap().text() {
                    Ok(name) => name,
                    Err(error) => return Some(LogicDialogAction::TextError(error.to_string())),
                };
                if name.is_empty() { return None; }
                self.page = Page::Canvas;
                return Some(LogicDialogAction::SetTag(name));
            }
            Hit::Instruction(opcode) => {
                let Page::Add { position, .. } = self.page else {
                    unreachable!()
                };
                self.canvas
                    .add_at(position, statement_editor::create(opcode));
                self.page = Page::Canvas;
            }
            Hit::Text => {}
        }
        None
    }
    pub fn input(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Option<LogicDialogAction> {
        if let UiInput::PointerMoved { x, y } = &event {
            self.set_pointer([*x, *y]);
        }
        if self.closing_ticks > 0.0
            && matches!(event, UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown)
        {
            return None;
        }
        let was_canvas = matches!(self.page, Page::Canvas);
        let action = self.input_page(event, bundle, metrics);
        let is_canvas = matches!(self.page, Page::Canvas);
        if was_canvas != is_canvas {
            if is_canvas {
                self.catalog = None;
                self.dialog_closing();
            }
            self.canvas.set_keyboard_active(is_canvas, metrics);
        }
        // Desktop queries the keyboard recipient immediately after dispatch.
        if matches!(self.page, Page::Add { .. }) && self.search_editor.is_none()
            || matches!(self.page, Page::Rename) && self.name_editor.is_none()
        {
            self.prepare_dialog_editor(metrics);
        }
        action
    }

    fn page_editor(&mut self) -> Option<&mut TextField> {
        match self.page {
            Page::Add { .. } => self.search_editor.as_mut(),
            Page::Rename => self.name_editor.as_mut(),
            _ => None,
        }
    }

    fn input_page(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Option<LogicDialogAction> {
        if self.content_picker.shown {
            let statement = self.content_statement.unwrap();
            if matches!(event, UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown) {
                let [x, y] = self.pointer;
                self.content_picker.input(UiInput::PointerMoved { x, y });
            }
            if let Some(symbol) = self.content_picker.input(event) {
                let field = LCanvas::content_field(&self.canvas.statement(statement).statement).unwrap();
                self.canvas.choose(statement, field, &symbol);
            }
            if self.content_picker.has_tabs() {
                self.canvas.set_content_tab(statement, self.content_picker.selected());
            }
            if !self.content_picker.shown { self.content_statement = None; }
            return None;
        }
        if self.color_picker.shown {
            let (color, commands) = self.color_picker.input_with_text(event, &self.field_style, metrics);
            if let Some(color) = color {
                let statement = self.color_statement.take().unwrap();
                let field = LCanvas::color_field(&self.canvas.statement(statement).statement).unwrap();
                let hex = color.to_string();
                let count = if color.a >= 1.0 { 6 } else { 8 };
                self.canvas.choose(statement, field, &format!("%{}", &hex[..count]));
            }
            if !self.color_picker.shown {
                self.color_statement = None;
                self.dialog_closing();
            }
            return (!commands.is_empty()).then_some(LogicDialogAction::TextField(commands));
        }
        // The scene table remains in front of the canvas until fadeOut removes it.
        if matches!(self.page, Page::Canvas)
            && matches!(event, UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown)
            && (self.content_picker.covers(self.pointer) || self.canvas.closing_over_pointer())
        {
            return None;
        }
        self.prepare(metrics);
        if self.has_pane() {
            self.layout_page(bundle, metrics);
            if self.pane.input(&event, self.pointer) {
                if !matches!(event, UiInput::Scroll { .. }) {
                    self.pressed = None;
                }
                return None;
            }
        }
        if matches!(self.page, Page::Canvas) && self.canvas.has_popup() {
            self.canvas.input(event, metrics);
            return None;
        }
        let composing = match self.page {
            Page::Canvas => self.canvas.composing(),
            _ => self.page_editor().is_some_and(|field| field.composition.is_some()),
        };
        let event = match event {
            UiInput::KeyEscape if composing => UiInput::TextField(TextFieldInput::ImeCancel),
            UiInput::KeyEnter | UiInput::KeyShiftEnter
            | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. })
                if composing => return None,
            event => event,
        };
        if matches!(self.page, Page::Canvas)
            && matches!(
                &event,
                UiInput::TextField(TextFieldInput::KeyDown {
                    key: TextFieldKey::Enter,
                    modifiers: TextModifiers { shift: true, .. }
                })
            )
        {
            self.show_add_dialog(self.canvas.statements.len());
            return None;
        }
        match &event {
            UiInput::KeyShiftEnter if matches!(self.page, Page::Canvas) => {
                self.show_add_dialog(self.canvas.statements.len());
                return None;
            }
            UiInput::KeyEscape => {
                self.pressed = None;
                self.canvas.cancel_press();
                return self.back_action();
            }
            UiInput::TextField(TextFieldInput::NativeFocusLost) => {
                self.pressed = None;
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(bundle, metrics);
                if self.pressed != Some(Hit::Text) && let Some(editor) = self.page_editor() {
                    editor.text_input(&TextFieldInput::NativeFocusLost, metrics);
                    editor.set_focused(false);
                }
                if self.pressed.is_some() && self.pressed != Some(Hit::Text) {
                    if matches!(self.page, Page::Canvas) {
                        self.canvas.cancel_press();
                        self.canvas.blur(metrics);
                    }
                    return None;
                }
            }
            UiInput::PointerUp => {
                if let Some(pressed) = self.pressed.take() && pressed != Hit::Text {
                    return if Some(pressed) == self.hit(bundle, metrics) {
                        self.activate(pressed)
                    } else {
                        None
                    };
                }
            }
            UiInput::KeyEnter | UiInput::KeyShiftEnter
            | UiInput::TextField(TextFieldInput::KeyDown {
                key: TextFieldKey::Enter,
                ..
            }) => {
                if let Page::Add { .. } = &self.page {
                    let search = self.search_editor.as_ref().unwrap();
                    if !self.mobile && search.focused() && !search.text_utf16().is_empty() {
                        if let Some(opcode) = self.catalog.as_ref().unwrap().first {
                            return self.activate(Hit::Instruction(opcode));
                        }
                    }
                } else if matches!(self.page, Page::Rename) {
                    return self.activate(Hit::ConfirmName);
                } else if matches!(self.page, Page::Clear) {
                    return self.activate(Hit::ConfirmClear);
                }
            }
            _ => {}
        }
        if matches!(self.page, Page::Canvas) {
            if let Some(action) = self.canvas.input(event, metrics) {
                match action {
                    CanvasAction::AddAt(position) => self.show_add_dialog(position),
                    CanvasAction::EffectColor(id) => {
                        let statement = &self.canvas.statement(id).statement;
                        let value = &statement.fields[LCanvas::color_field(statement).unwrap()];
                        let mut current = Pal::ACCENT;
                        // LStatement.col deliberately keeps accent for an invalid color literal.
                        if let Some(hex) = value.strip_prefix('%') {
                            if let Ok(color) = Color::value_of(hex) { current = color; }
                        }
                        self.color_statement = Some(id);
                        self.color_picker.show(current, true);
                    }
                    CanvasAction::SelectEffect(id) => return Some(LogicDialogAction::SelectEffect(id)),
                    CanvasAction::SelectContent(id) => return Some(LogicDialogAction::SelectContent(id)),
                    CanvasAction::TextField(commands) => {
                        return Some(LogicDialogAction::TextField(commands));
                    }
                    CanvasAction::TextError(error) => {
                        return Some(LogicDialogAction::TextError(error));
                    }
                }
            }
        } else {
            let [x, y] = self.pointer;
            if let Some(editor) = self.page_editor() {
                if matches!(event, UiInput::PointerDown) {
                    editor.input(&UiInput::PointerMoved { x, y }, metrics);
                }
                let response = editor.input(&event, metrics);
                if response.changed && matches!(self.page, Page::Add { .. }) {
                    self.catalog = None;
                }
                let commands: Vec<_> = response
                    .commands
                    .into_iter()
                    .filter_map(|command| match command {
                        TextFieldCommand::Typed(_) | TextFieldCommand::TraverseFocus { .. } => None,
                        command => Some(command),
                    })
                    .collect();
                if !commands.is_empty() {
                    return Some(LogicDialogAction::TextField(commands));
                }
            }
        }
        None
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        self.prepare(metrics);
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
        if !self.canvas.selection_visible() {
            self.canvas.draw(list, bundle, styles, metrics);
        }
        for (index, (hit, label)) in [
            (Hit::Back, "@back"),
            (Hit::Edit, "@edit"),
            (Hit::Variables, if self.should_show_variables() { "@variables" } else { "@logic.globals" }),
            (Hit::Add, "@add"),
        ].into_iter().enumerate() {
            self.draw_button(list, styles, hit, bundle.resolve(label), self.toolbar(index),
                hit == Hit::Add && !self.canvas.can_add(), false);
        }
        if self.canvas.selection_visible() {
            self.canvas.draw(list, bundle, styles, metrics);
        }
        if matches!(self.page, Page::Canvas) {
            if self.color_picker.shown {
                self.color_picker.draw_with_text(list, bundle, styles, &self.field_style, metrics);
            }
            self.content_picker.draw(list, bundle, styles);
            list.reset();
            return;
        }
        let s = self.scale;
        self.layout_page(bundle, metrics);
        if let Some(variables) = &self.covered_variables {
            styles.get("defaultDialog").drawable("stageBackground").unwrap()
                .draw(list, Bounds::new(0.0, 0.0, self.width, self.height), s, 1.0);
            self.draw_title(list, bundle.resolve("@variables"), metrics);
            self.draw_variables(list, bundle, styles, metrics, variables);
            variables.draw_bar(list, styles, s, 1.0);
            self.draw_button(list, styles, Hit::Back, bundle.resolve("@back"), self.variables_footer(0), false, false);
        }
        styles.get("defaultDialog").drawable("stageBackground").unwrap()
            .draw(list, Bounds::new(0.0, 0.0, self.width, self.height), s, 1.0);
        if matches!(self.page, Page::Clear | Page::Rename) {
            self.draw_modal(list, bundle, styles, metrics);
            list.reset();
            return;
        }
        let title = match self.page {
            Page::Edit => "@editor.export",
            Page::Add { .. } => "@add",
            Page::Variables { globals: true } => "@logic.globals",
            Page::Variables { globals: false } => "@variables",
            _ => unreachable!(),
        };
        self.draw_title(list, bundle.resolve(title), metrics);
        match self.page {
            Page::Edit => {
                let widget = self.pane.widget();
                list.push_clip(self.pane.viewport().rect());
                list.color = WHITE;
                list.nine_patch("button", [widget.x + 10.0 * s, widget.y + 10.0 * s,
                    widget.width - 20.0 * s, widget.height - 20.0 * s], s);
                for (index, (hit, label)) in self.edit_options().into_iter().enumerate() {
                    self.draw_button(list, styles, hit, bundle.resolve(label), self.menu_button(index),
                        hit == Hit::Paste && !matches!(self.clipboard, ClipboardState::Text), true);
                }
                list.pop_clip();
            }
            Page::Add { .. } => self.draw_add(list, styles, metrics),
            Page::Variables { globals: true } => {
                let widget = self.pane.widget();
                let (name_width, description_width, content_height) = self.global_layout(bundle, metrics);
                let stub = 8.0 * self.scale;
                let gap = 4.0 * self.scale;
                let description_pane_width = description_width
                    + (4.0 + self.pane_padding[0] + self.pane_padding[1]) * self.scale;
                let width = stub * 2.0 + name_width + description_pane_width + gap * 2.0;
                let x = widget.x + (widget.width - width - 6.0 * self.scale) / 2.0;
                let mut y = widget.y + (widget.height + content_height) / 2.0 - 10.0 * self.scale;
                list.push_clip(self.pane.viewport().rect());
                for entry in &self.globals {
                    if entry.section() {
                        let label_height = metrics.line_height(FontKind::Default, self.scale);
                        y -= 4.0 * self.scale;
                        list.color = Pal::ACCENT;
                        list.text(bundle.resolve(&format!("@lglobal.{}", entry.name)),
                            [x + width / 2.0, y - label_height / 2.0],
                            self.scale, 0.0, align::CENTER, FontKind::Default);
                        y -= label_height + 6.0 * self.scale;
                        list.rect(x, y, width, 4.0 * self.scale);
                        y -= 8.0 * self.scale;
                    } else {
                        let height = self.global_row_height(entry, bundle, metrics, description_width);
                        y -= height;
                        list.color = Pal::GRAY;
                        list.color.mul(0.5);
                        list.rect(x, y, stub, height);
                        let name_x = x + stub;
                        list.color = Pal::GRAY;
                        list.rect(name_x, y, name_width, height);
                        list.color = WHITE;
                        list.text(format!(" {} ", entry.name), [name_x, y + height / 2.0],
                            self.scale, 0.0, align::LEFT, FontKind::Outline);
                        let description_x = name_x + name_width + gap + stub;
                        list.color = Pal::GRAY;
                        list.color.mul(0.5);
                        list.rect(description_x - stub, y, stub, height);
                        list.color = WHITE;
                        list.nine_patch("pane", [description_x, y, description_pane_width, height], self.scale);
                        list.text_wrapped(entry.description(bundle),
                            [description_x + (self.pane_padding[0] + 2.0) * self.scale,
                                y + (height + (self.pane_padding[3] - self.pane_padding[2]) * self.scale) / 2.0],
                            description_width, self.scale, align::LEFT, FontKind::Outline);
                        y -= gap;
                    }
                }
                list.pop_clip();
            }
            Page::Variables { globals: false } => self.draw_variables(list, bundle, styles, metrics, &self.pane),
            _ => unreachable!(),
        }
        self.pane.draw_bar(list, styles, s, 1.0);
        self.draw_button(list, styles, Hit::Back, bundle.resolve("@back"), self.footer(), false, false);
        list.reset();
    }

    fn draw_title(&self, list: &mut DrawList, title: &str, metrics: &impl TextMetrics) {
        let s = self.scale;
        let title_height = metrics.line_height(FontKind::Default, s);
        let title_y = self.height - self.window_padding[2] * s - title_height;
        list.color = Pal::ACCENT;
        list.text(title, [self.width / 2.0, title_y + title_height / 2.0],
            s, 0.0, align::CENTER, FontKind::Default);
        list.rect((self.window_padding[0] + 4.0) * s, title_y - 7.0 * s,
            self.width - (self.window_padding[0] + self.window_padding[1] + 8.0) * s, 3.0 * s);
    }

    fn draw_variables(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics, pane: &LogicPane) {
        let s = self.scale;
        let rows = &self.variables;
        let widget = pane.widget();
        let stub = 8.0 * self.scale;
        let gap = 4.0 * self.scale;
        let (name_width, type_width, width) = self.variable_layout(metrics);
        let value_width = (148.0 + self.pane_padding[0] + self.pane_padding[1]) * self.scale;
        let x = widget.x + (10.0 + self.button_padding[0]) * s;
        let top = widget.y + widget.height - (10.0 + self.button_padding[2]) * s;
        let height = 45.0 * self.scale;
        list.push_clip(pane.viewport().rect());
        list.color = WHITE;
        list.nine_patch("button",
            [x - self.button_padding[0] * self.scale,
                top - (rows.len() as f32 * 49.0 + self.button_padding[3]) * self.scale,
                width + (self.button_padding[0] + self.button_padding[1]) * self.scale,
                (rows.len() as f32 * 49.0 + self.button_padding[2] + self.button_padding[3]) * self.scale],
            self.scale);
        for (index, row) in rows.iter().enumerate() {
            let y = top - index as f32 * 49.0 * self.scale - height;
            list.color = Pal::GRAY;
            list.color.mul(0.5);
            list.rect(x, y, stub, height);
            list.color = Pal::GRAY;
            list.rect(x + stub, y, name_width, height);
            list.color = Pal::ACCENT;
            list.text(format!(" {} ", row.name), [x + stub, y + height / 2.0],
                self.scale, 0.0, align::LEFT, FontKind::Outline);
            let value_x = x + stub * 2.0 + name_width + gap;
            list.color = Pal::GRAY;
            list.color.mul(0.5);
            list.rect(value_x - stub, y, stub, height);
            list.color = WHITE;
            list.nine_patch("pane", [value_x, y, value_width, height], self.scale);
            list.color = lerp_color(WHITE, Pal::ACCENT, row.changed_ticks / 12.0);
            // Arc's nested table centers its wrapped label; the 45-high cell does not clip it.
            list.text_wrapped(&row.value,
                [value_x + (self.pane_padding[0] + 4.0) * self.scale,
                    y + (height + (self.pane_padding[3] - self.pane_padding[2]) * self.scale) / 2.0],
                140.0 * self.scale, self.scale, align::LEFT, FontKind::Outline);
            let type_x = value_x + value_width + gap + stub;
            list.color = row.type_color;
            list.color.mul(0.5);
            list.rect(type_x - stub, y, stub, height);
            list.color = row.type_color;
            list.rect(type_x, y, type_width, height);
            list.color = WHITE;
            list.text(format!(" {} ", row.type_name), [type_x, y + height / 2.0],
                self.scale, 0.0, align::LEFT, FontKind::Outline);
        }
        list.pop_clip();
        self.draw_button(list, styles, Hit::Globals, bundle.resolve("@logic.globals"),
            self.variables_footer(1), false, false);
    }

    fn draw_modal(&mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics) {
        let s = self.scale;
        let center = self.width / 2.0;
        let line = metrics.line_height(FontKind::Default, s);
        let cancel = self.modal_button(0, bundle, metrics);
        let ok = self.modal_button(1, bundle, metrics);
        let (hit, disabled) = if matches!(self.page, Page::Clear) {
            let text = bundle.resolve("@logic.clear.confirm");
            let width = self.confirm_width();
            let height = metrics.wrapped_height(text, FontKind::Default, s, width);
            let bottom = ok.y + ok.height + 12.0 * s;
            list.color = WHITE;
            list.text_wrapped(text, [center, bottom + height / 2.0],
                width, s, align::CENTER, FontKind::Default);
            list.color = Pal::ACCENT;
            list.rect(center - width / 2.0, bottom + height + 11.0 * s, width, 3.0 * s);
            list.text(bundle.resolve("@confirm"), [center, bottom + height + 18.0 * s + line / 2.0],
                s, 0.0, align::CENTER, FontKind::Default);
            (Hit::ConfirmClear, false)
        } else {
            let editor = self.name_editor.as_mut().unwrap();
            let b = editor.bounds;
            editor.draw(list, metrics, 1.0);
            list.color = WHITE;
            list.text(bundle.resolve("@editor.name"), [center, b.y + b.height + 6.0 * s + line / 2.0],
                s, 0.0, align::CENTER, FontKind::Default);
            list.color = Pal::ACCENT;
            list.rect(b.x, b.y + b.height + line + 11.0 * s, b.width, 4.0 * s);
            (Hit::ConfirmName, editor.text_utf16().is_empty())
        };
        self.draw_button(list, styles, Hit::Cancel, bundle.resolve("@cancel"), cancel, false, false);
        self.draw_button(list, styles, hit, bundle.resolve("@ok"), ok, disabled, false);
    }

    fn draw_button(&self, list: &mut DrawList, styles: &Styles, hit: Hit, label: &str,
        bounds: Bounds, disabled: bool, flat: bool) {
        let [x, y] = self.pointer;
        let over = bounds.contains(x, y) && (!flat || self.pane.viewport().contains(x, y));
        let state = if disabled && !flat {
            "disabled"
        } else if over && !disabled {
            if self.pressed == Some(hit) { "down" } else { "over" }
        } else { "up" };
        let style = styles.get(if flat { "flatt" } else { "defaultt" });
        style.drawable(state).unwrap().draw(list, bounds, self.scale, 1.0);
        let icon = match hit {
            Hit::Cancel if matches!(self.page, Page::Rename) => None,
            Hit::Cancel => Some("cancel"),
            Hit::Back => Some("left"),
            Hit::Edit | Hit::Rename => Some("edit"),
            Hit::Variables => Some("menu"),
            Hit::Add => Some("add"),
            Hit::Clear => Some("cancel"),
            Hit::Copy => Some("copy"),
            Hit::Paste => Some("download"),
            Hit::Restart => Some("refresh"),
            Hit::Globals => Some("list"),
            Hit::ConfirmClear => Some("ok"),
            Hit::ConfirmName => None,
            Hit::Instruction(_) | Hit::Text => unreachable!(),
        };
        let s = self.scale;
        let mut left = bounds.x + if flat { 12.0 * s } else { self.button_padding[0] * s };
        let right = bounds.x + bounds.width - if flat { 0.0 } else { self.button_padding[1] * s };
        let center = bounds.y + bounds.height / 2.0;
        if let Some(icon) = icon {
            let size = self.icon_sizes[icon];
            list.color = WHITE;
            icon_draw::centered(list, icon_code(icon).unwrap(), [left + size / 2.0, center]);
            left += size;
        }
        list.color = style.color(if disabled { "disabledFontColor" } else { "fontColor" }).unwrap();
        list.text_wrapped(label, [(left + right) / 2.0, center], right - left, s, align::CENTER, FontKind::Default);
    }
}

pub fn type_name(variable: &LVar) -> &'static str {
    if !variable.isobj {
        return "number";
    }
    match &variable.objval {
        None => "null",
        Some(LogicObject::String(_)) => "string",
        Some(LogicObject::Item(_) | LogicObject::Liquid(_) | LogicObject::Status(_) | LogicObject::Block(_) | LogicObject::UnitType(_) | LogicObject::Weather(_) | LogicObject::TeamEntry(_) | LogicObject::Content { .. }) => "content",
        Some(LogicObject::Building(_)) => "building",
        Some(LogicObject::Team(_)) => "team",
        Some(LogicObject::Unit(_)) => "unit",
        Some(LogicObject::Access(_)) => "enum",
        _ => "unknown",
    }
}
pub fn type_color(variable: &LVar) -> Color {
    match type_name(variable) {
        "number" => Pal::PLACE,
        "null" => Color::DARK_GRAY,
        "string" => Pal::AMMO,
        "content" => Pal::LOGIC_OPERATIONS,
        "building" => Pal::LOGIC_BLOCKS,
        "team" | "unit" => Pal::LOGIC_UNITS,
        "enum" => Pal::LOGIC_IO,
        _ => WHITE,
    }
}
fn variable_text(value: &LVar, world: &World, units: &UnitWorld) -> String {
    if value.isobj {
        match &value.objval {
            Some(object) => String::from_utf16_lossy(&world.processors.object_name(object, world, units)),
            None => "null".into(),
        }
    } else if (value.numval - java_round(value.numval) as f64).abs() < 0.00001 {
        java_round(value.numval).to_string()
    } else {
        java_double_string(value.numval)
    }
}
