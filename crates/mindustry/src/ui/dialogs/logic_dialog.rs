// Source: core/src/mindustry/logic/LogicDialog.java
// Source: core/src/mindustry/logic/GlobalVarsDialog.java
pub mod content_picker;

use content_picker::{ContentPicker, ContentPickerKind};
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
use std::collections::HashSet;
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
    Add { position: usize, scroll: f32 },
    Variables { globals: bool, scroll: f32 },
    Rename,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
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
    /// Captured LogicBuild.showEditDialog(forceEditor) submission policy.
    pub force_editor_submission: bool,
    effect_color: super::color_picker::ColorPicker,
    content_picker: ContentPicker,
    content_statement: Option<crate::ui::logic::StatementId>,
    global_source: Option<crate::logic::global_vars::VarEntriesRef>,
    effect_color_statement: Option<crate::ui::logic::StatementId>,
    processor_ref: Option<BuildingRef>,
    executor_vars: Vec<VarRef>,
    original: String,
    force_restart: bool,
    has_executor: bool,
    /// The processor's variables pane stays open underneath GlobalVarsDialog.
    covered_variables_scroll: Option<f32>,
    variable_counter: f32,
    status_names: HashSet<String>,
    search_editor: Option<TextField>,
    name_editor: Option<TextField>,
    field_style: TextFieldStyle,
    pane_padding: [f32; 4],
    button_padding: [f32; 4],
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
            force_editor_submission: false,
            effect_color: Default::default(),
            content_picker: Default::default(),
            content_statement: None,
            global_source: None,
            effect_color_statement: None,
            processor_ref: None,
            executor_vars: Vec::new(),
            original: String::new(),
            force_restart: false,
            has_executor: false,
            covered_variables_scroll: None,
            variable_counter: -1.0,
            status_names: HashSet::new(),
            search_editor: None,
            name_editor: None,
            field_style: TextFieldStyle::default(),
            pane_padding: [0.0; 4],
            button_padding: [0.0; 4],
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
    /// Edit, add, variables and globals are separate BaseDialog instances.
    /// Clear/rename use UI's plain Dialog; the content picker is a scene table.
    pub(crate) fn base_dialog_visibility(&self) -> [bool; 6] {
        [self.shown, self.shown && matches!(self.page, Page::Edit),
            self.shown && matches!(self.page, Page::Add { .. }),
            self.shown && self.showing_variables(),
            self.shown && matches!(self.page, Page::Variables { globals: true, .. }),
            self.effect_color.shown]
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.canvas.cancel_native_repeat(field_id);
        self.effect_color.cancel_native_repeat(field_id);
        for field in [&mut self.search_editor, &mut self.name_editor].into_iter().flatten() { field.cancel_native_repeat(field_id); }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.content_picker.shown { return None; }
        if self.effect_color.shown { return self.effect_color.focused_text_field_id(); }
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
    }
    fn prepare_dialog_editor(&mut self, metrics: &impl TextMetrics) {
        let search_bounds = self.search_bounds();
        let name_bounds = self.menu_button(0, 2);
        let editor = match self.page {
            Page::Add { .. } => Some((
                self.search_editor.get_or_insert_with(|| {
                    let mut editor = TextField::new("", metrics);
                    editor.set_focused(true);
                    editor
                }),
                search_bounds,
            )),
            Page::Rename => Some((
                self.name_editor.get_or_insert_with(|| {
                    let mut editor = TextField::new(&self.tag, metrics);
                    editor.max_length = LogicBlock::MAX_NAME_LENGTH;
                    editor.set_cursor_position(editor.text_utf16().len());
                    editor.set_focused(true);
                    editor
                }),
                name_bounds,
            )),
            _ => None,
        };
        if let Some((editor, bounds)) = editor {
            editor.scale = self.scale;
            editor.style = self.field_style.clone();
            editor.set_bounds(bounds, metrics);
            editor.prepare(metrics);
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.effect_color.resize(width, height, scale);
        self.content_picker.resize(width, height, scale);
        if matches!(self.page, Page::Variables { globals: true, .. }) {
            self.refresh_global_entries();
        }
        self.width = width;
        self.height = height;
        self.scale = scale;
        let bottom = if self.portrait() { 142.0 } else { 74.0 } * scale;
        self.canvas.resize(
            Bounds::new(0.0, bottom, width, height - bottom),
            [width, height],
            scale,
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
        let status_names = parser.status_names.clone();
        let result = self.canvas.load_parser(parser);
        // LogicDialog.show logs the original parse error, then loads an empty
        // canvas and still shows the dialog. The returned error is for logging.
        if result.is_err() {
            self.canvas.clear_statements();
        }
        self.content_picker.hide();
        self.content_statement = None;
        self.status_names = status_names;
        self.canvas.privileged = privileged;
        self.canvas.scroll = 0.0;
        self.original = code.into();
        self.force_restart = false;
        self.page = Page::Canvas;
        self.variable_counter = -1.0;
        self.covered_variables_scroll = None;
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
        let mut parser = LParser::new(text, self.canvas.privileged);
        parser.status_names = self.status_names.clone();
        self.canvas.load_parser(parser)?;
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
        self.page = Page::Add {
            position,
            scroll: 0.0,
        };
    }
    /// LogicDialog constructs each inspector from the executor's current vars.
    /// Rows retain those actual LVars until this inspector is closed, including
    /// if another configuration replaces the executor array while it is open.
    pub fn show_variables(&mut self, world: &World, units: &UnitWorld) {
        self.global_source = Some(world.processors.globals.get_entries());
        self.refresh_global_entries();
        self.executor_vars.clear();
        if let Some(reference) = &self.processor_ref {
            let LogicState::Processor(processor) = super::building_view::logic_state(world, units, reference) else {
                unreachable!()
            };
            self.executor_vars = processor.executor.vars.clone();
        }
        self.has_executor = !self.executor_vars.is_empty();
        self.variables.clear();
        self.variable_counter = -1.0;
        self.covered_variables_scroll = None;
        self.page = Page::Variables {
            globals: !self.has_executor || self.in_editor,
            scroll: 0.0,
        };
    }
    pub fn showing_variables(&self) -> bool {
        matches!(self.page, Page::Variables { globals: false, .. })
            || self.covered_variables_scroll.is_some()
                && matches!(self.page, Page::Variables { globals: true, .. })
    }
    pub fn update(&mut self, delta_ticks: f32) {
        self.closing_ticks = (self.closing_ticks - delta_ticks).max(0.0);
        self.canvas.update(delta_ticks);
        self.content_picker.update(delta_ticks);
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
        let opcode = self.canvas.statements.iter().find(|entry| entry.id == statement).unwrap().statement.opcode.as_str();
        let kind = match opcode {
            "sensor" => ContentPickerKind::Sensor,
            "setprop" => ContentPickerKind::SetProp,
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
        if !self.shown || self.effect_color.shown || !matches!(self.page, Page::Canvas) {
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

    /// No editor-side execution is performed. The rows reference the same
    /// processor variables the running world's LExecutor owns.
    pub fn refresh_world_variables(&mut self, world: &World, units: &UnitWorld, delta_ticks: f32) {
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
        for row in &mut self.variables {
            row.changed_ticks = (row.changed_ticks - delta_ticks).max(0.0);
        }
        let first = self.variable_counter < 0.0;
        self.variable_counter += delta_ticks;
        if !first && self.variable_counter < 15.0 {
            return;
        }
        self.variable_counter = 0.0;
        let names = |object: &LogicObject| {
            String::from_utf16_lossy(&world.processors.object_name(object, world, units))
        };
        if self.processor.is_some() {
            update_rows(
                &mut self.variables,
                self.executor_vars
                    .iter()
                    .filter(|var| !var.borrow().constant),
                &names,
            );
        }
    }

    fn portrait(&self) -> bool {
        self.width < self.height
    }
    fn toolbar(&self, index: usize) -> Bounds {
        let columns = if self.portrait() { 2 } else { 4 };
        Bounds::new(
            self.width / 2.0 - columns as f32 * 80.0 * self.scale
                + (index % columns) as f32 * 160.0 * self.scale,
            (8.0 + if self.portrait() {
                (1 - index / 2) as f32 * 64.0
            } else {
                0.0
            }) * self.scale,
            160.0 * self.scale,
            64.0 * self.scale,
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
    fn pane(&self) -> Bounds {
        Bounds::new(
            self.width * 0.05,
            82.0 * self.scale,
            self.width * 0.9,
            self.height - 150.0 * self.scale,
        )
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
    fn menu_button(&self, index: usize, count: usize) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 140.0 * self.scale,
            self.height / 2.0 + count as f32 * 30.0 * self.scale
                - (index + 1) as f32 * 60.0 * self.scale,
            280.0 * self.scale,
            60.0 * self.scale,
        )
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
    fn search_bounds(&self) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            self.width / 2.0 - 240.0 * self.scale,
            pane.y + pane.height - 46.0 * self.scale,
            480.0 * self.scale,
            42.0 * self.scale,
        )
    }
    fn catalog(
        &self,
        bundle: &Bundle,
    ) -> (
        Vec<(&'static str, Bounds)>,
        Vec<(&'static str, Bounds)>,
        f32,
    ) {
        let Page::Add { scroll, .. } = &self.page else {
            unreachable!()
        };
        let mut options = Vec::new();
        let mut headings = Vec::new();
        let x = self.width / 2.0 - 240.0 * self.scale;
        let start = self.search_bounds().y - 4.0 * self.scale;
        let mut y = start + scroll;
        let search = match self.search_editor.as_ref().unwrap().text() {
            Ok(search) => search,
            // Statement names and bundle text are Unicode scalar strings;
            // an unmatched surrogate in the raw Java search string matches none.
            Err(_) => return (Vec::new(), Vec::new(), 0.0),
        };
        let available = statement_editor::available(
            self.canvas.privileged,
            self.logic_unit_control,
            &search,
            bundle,
            self.canvas.localized,
        );
        for category in ["io", "block", "operation", "control", "unit", "world"] {
            let statements: Vec<_> = available
                .iter()
                .filter(|spec| statement_editor::category(spec.opcode) == category)
                .collect();
            if statements.is_empty() {
                continue;
            }
            y -= 36.0 * self.scale;
            headings.push((
                category,
                Bounds::new(x, y, 480.0 * self.scale, 36.0 * self.scale),
            ));
            let mut column = 0;
            for spec in statements {
                options.push((
                    spec.opcode,
                    Bounds::new(
                        x + column as f32 * 160.0 * self.scale,
                        y - 50.0 * self.scale,
                        160.0 * self.scale,
                        50.0 * self.scale,
                    ),
                ));
                column += 1;
                if column == 3 {
                    column = 0;
                    y -= 50.0 * self.scale;
                }
            }
            if column != 0 {
                y -= 50.0 * self.scale;
            }
        }
        (options, headings, start + scroll - y)
    }
    fn hit(&self, bundle: &Bundle) -> Option<Hit> {
        let has = |b: Bounds| b.contains(self.pointer[0], self.pointer[1]);
        if matches!(self.page, Page::Canvas) {
            for (index, hit) in [Hit::Back, Hit::Edit, Hit::Variables, Hit::Add]
                .into_iter()
                .enumerate()
            {
                if (hit != Hit::Add || self.canvas.can_add()) && has(self.toolbar(index)) {
                    return Some(hit);
                }
            }
        } else if has(self.back()) {
            return Some(Hit::Back);
        }
        match &self.page {
            Page::Edit => {
                let options = self.edit_options();
                for (index, (hit, _)) in options.iter().enumerate() {
                    if (*hit != Hit::Paste || matches!(self.clipboard, ClipboardState::Text))
                        && has(self.menu_button(index, options.len()))
                    {
                        return Some(*hit);
                    }
                }
            }
            Page::Clear if has(self.menu_button(1, 2)) => return Some(Hit::ConfirmClear),
            Page::Rename if has(self.menu_button(0, 2)) => return Some(Hit::Text),
            Page::Rename if has(self.menu_button(1, 2)) => return Some(Hit::ConfirmName),
            Page::Add { .. } => {
                if has(self.search_bounds()) {
                    return Some(Hit::Text);
                }
                let pane = self.pane();
                if has(pane) && self.pointer[1] < self.search_bounds().y {
                    for (opcode, bounds) in self.catalog(bundle).0 {
                        if has(bounds) {
                            return Some(Hit::Instruction(opcode));
                        }
                    }
                }
            }
            _ => {}
        }
        if matches!(self.page, Page::Variables { globals: false, .. })
            && has(Bounds::new(
                self.width / 2.0 + 115.0 * self.scale,
                8.0 * self.scale,
                210.0 * self.scale,
                64.0 * self.scale,
            ))
        {
            return Some(Hit::Globals);
        }
        None
    }
    fn back_action(&mut self) -> Option<LogicDialogAction> {
        match self.page {
            Page::Canvas => Some(LogicDialogAction::Apply),
            Page::Variables { globals: true, .. } => {
                self.page = match self.covered_variables_scroll.take() {
                    Some(scroll) => Page::Variables { globals: false, scroll },
                    None => Page::Canvas,
                };
                None
            }
            Page::Variables { globals: false, .. } => {
                self.page = Page::Canvas;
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
            Hit::Back => return self.back_action(),
            Hit::Edit => self.page = Page::Edit,
            Hit::Add => self.show_add_dialog(self.canvas.statements.len()),
            Hit::Variables => return Some(LogicDialogAction::VariablesShown(true)),
            Hit::Globals => {
                let Page::Variables { globals: false, scroll } = self.page else {
                    unreachable!()
                };
                self.refresh_global_entries();
                self.covered_variables_scroll = Some(scroll);
                self.page = Page::Variables {
                    globals: true,
                    scroll: 0.0,
                };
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
                let opcode = self.canvas.statements.iter().find(|entry| entry.id == statement).unwrap().statement.opcode.as_str();
                let field = match opcode { "sensor" => 2, "setprop" => 0, _ => unreachable!() };
                self.canvas.choose(statement, field, &symbol);
            }
            self.canvas.set_content_tab(statement, self.content_picker.selected());
            if !self.content_picker.shown { self.content_statement = None; }
            return None;
        }
        if self.effect_color.shown {
            let (color, commands) = self.effect_color.input_with_text(event, &self.field_style, metrics);
            if let Some(color) = color {
                let statement = self.effect_color_statement.take().unwrap();
                let hex = color.to_string();
                let count = if color.a >= 1.0 { 6 } else { 8 };
                self.canvas.choose(statement, 4, &format!("%{}", &hex[..count]));
            }
            if !self.effect_color.shown {
                self.effect_color_statement = None;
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
                if let Some(editor) = self.page_editor() {
                    editor.input(&UiInput::PointerUp, metrics);
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(bundle);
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
                    return if Some(pressed) == self.hit(bundle) {
                        self.activate(pressed)
                    } else {
                        None
                    };
                }
            }
            UiInput::KeyEnter
            | UiInput::TextField(TextFieldInput::KeyDown {
                key: TextFieldKey::Enter,
                ..
            }) => {
                if let Page::Add { .. } = &self.page {
                    let search = self.search_editor.as_ref().unwrap();
                    if search.focused() && !search.text_utf16().is_empty() {
                        if let Some((opcode, _)) = self.catalog(bundle).0.first() {
                            return self.activate(Hit::Instruction(opcode));
                        }
                    }
                } else if matches!(self.page, Page::Rename) {
                    return self.activate(Hit::ConfirmName);
                }
            }
            UiInput::Scroll { amount } => {
                let visible = self.pane().height;
                let content = match &self.page {
                    Page::Add { .. } => self.catalog(bundle).2 + 50.0 * self.scale,
                    Page::Variables { globals: true, .. } => self.global_layout(bundle, metrics).2,
                    Page::Variables { globals: false, .. } => {
                        (self.variables.len() as f32 * 49.0
                            + 20.0 + self.button_padding[2] + self.button_padding[3]) * self.scale
                    }
                    _ => 0.0,
                };
                match &mut self.page {
                    Page::Add { scroll, .. } | Page::Variables { scroll, .. } => {
                        *scroll = (*scroll + amount * 40.0 * self.scale)
                            .clamp(0.0, (content - visible).max(0.0))
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if matches!(self.page, Page::Canvas) {
            if let Some(action) = self.canvas.input(event, metrics) {
                match action {
                    CanvasAction::AddAt(position) => self.show_add_dialog(position),
                    CanvasAction::EffectColor(id) => {
                        let value = &self.canvas.statements.iter().find(|entry| entry.id == id).unwrap().statement.fields[4];
                        let mut current = Pal::ACCENT;
                        // LStatement.col deliberately keeps accent for an invalid color literal.
                        if let Some(hex) = value.strip_prefix('%') {
                            if let Ok(color) = Color::value_of(hex) { current = color; }
                        }
                        self.effect_color_statement = Some(id);
                        self.effect_color.show(current, true);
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
                if response.changed {
                    if let Page::Add { scroll, .. } = &mut self.page {
                        *scroll = 0.0;
                    }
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
        if matches!(self.page, Page::Canvas) {
            if !self.canvas.selection_visible() {
                self.canvas.draw(list, bundle, styles, metrics);
            }
            for (index, (label, disabled)) in [
                ("@back", false),
                ("@edit", false),
                (
                    if self.has_executor && !self.in_editor {
                        "@variables"
                    } else {
                        "@logic.globals"
                    },
                    false,
                ),
                ("@add", !self.canvas.can_add()),
            ]
            .into_iter()
            .enumerate()
            {
                button(
                    list,
                    styles,
                    bundle.resolve(label),
                    self.toolbar(index),
                    self.scale,
                    disabled,
                );
            }
            if self.canvas.selection_visible() {
                self.canvas.draw(list, bundle, styles, metrics);
            }
            if self.effect_color.shown {
                self.effect_color.draw_with_text(list, bundle, styles, &self.field_style, metrics);
            }
            self.content_picker.draw(list, bundle, styles);
            return;
        }
        let title = match self.page {
            Page::Edit => "@editor.export",
            Page::Clear => "@clear",
            Page::Add { .. } => "@add",
            Page::Variables { globals: true, .. } => "@logic.globals",
            Page::Variables { .. } => "@variables",
            Page::Rename => "@editor.worldprocessors.editname",
            Page::Canvas => unreachable!(),
        };
        list.color = Pal::ACCENT;
        list.text(
            bundle.resolve(title),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        match &self.page {
            Page::Edit => {
                let options = self.edit_options();
                for (index, (hit, label)) in options.iter().enumerate() {
                    button(
                        list,
                        styles,
                        bundle.resolve(label),
                        self.menu_button(index, options.len()),
                        self.scale,
                        *hit == Hit::Paste && !matches!(self.clipboard, ClipboardState::Text),
                    );
                }
            }
            Page::Clear => {
                let b = self.menu_button(0, 2);
                list.color = WHITE;
                list.text_wrapped(
                    bundle.resolve("@logic.clear.confirm"),
                    [b.x, b.y + b.height / 2.0],
                    b.width,
                    self.scale,
                    align::CENTER,
                    FontKind::Default,
                );
                button(
                    list,
                    styles,
                    bundle.resolve("@ok"),
                    self.menu_button(1, 2),
                    self.scale,
                    false,
                );
            }
            Page::Rename => {
                let editor = self.name_editor.as_mut().unwrap();
                editor.draw(list, metrics, 1.0);
                button(
                    list,
                    styles,
                    bundle.resolve("@ok"),
                    self.menu_button(1, 2),
                    self.scale,
                    false,
                );
            }
            Page::Add { .. } => {
                let search_bounds = self.search_bounds();
                let editor = self.search_editor.as_mut().unwrap();
                editor.draw(list, metrics, 1.0);
                let pane = self.pane();
                list.push_clip([pane.x, pane.y, pane.width, search_bounds.y - pane.y]);
                let (options, headings, _) = self.catalog(bundle);
                for (category, bounds) in headings {
                    list.color = Pal::GRAY;
                    list.text(
                        bundle
                            .get(&format!("lcategory.{category}"))
                            .unwrap_or(category),
                        [bounds.x + 8.0 * self.scale, bounds.y + bounds.height / 2.0],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
                for (opcode, bounds) in options {
                    styles
                        .get("flatt")
                        .drawable("up")
                        .unwrap()
                        .draw(list, bounds, self.scale, 1.0);
                    list.color = statement_editor::color(opcode);
                    list.text(
                        statement_editor::localized_name(opcode, bundle, self.canvas.localized),
                        [
                            bounds.x + bounds.width / 2.0,
                            bounds.y + bounds.height / 2.0,
                        ],
                        self.scale,
                        0.0,
                        align::CENTER,
                        FontKind::Outline,
                    );
                }
                list.pop_clip();
            }
            Page::Variables {
                globals: true,
                scroll,
            } => {
                let pane = self.pane();
                let (name_width, description_width, content_height) = self.global_layout(bundle, metrics);
                let stub = 8.0 * self.scale;
                let gap = 4.0 * self.scale;
                let description_pane_width = description_width
                    + (4.0 + self.pane_padding[0] + self.pane_padding[1]) * self.scale;
                let width = stub * 2.0 + name_width + description_pane_width + gap * 2.0;
                let x = (self.width - width - 6.0 * self.scale) / 2.0;
                let mut y = pane.y + pane.height + scroll - 10.0 * self.scale
                    - (pane.height - content_height).max(0.0) / 2.0;
                list.push_clip(pane.rect());
                for entry in &self.globals {
                    if entry.section() {
                        let label_height = metrics.line_height(FontKind::Default, self.scale);
                        y -= 4.0 * self.scale;
                        list.color = Pal::ACCENT;
                        list.text(entry.description(bundle), [x + width / 2.0, y - label_height / 2.0],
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
            Page::Variables { globals: false, scroll } => {
                let rows = &self.variables;
                let pane = self.pane();
                let stub = 8.0 * self.scale;
                let gap = 4.0 * self.scale;
                let name_width = rows.iter().map(|row| metrics.width(&format!(" {} ", row.name),
                    FontKind::Outline, self.scale)).fold(0.0, f32::max);
                let type_width = rows.iter().map(|row| metrics.width(&format!(" {} ", row.type_name),
                    FontKind::Outline, self.scale)).fold(120.0 * self.scale, f32::max);
                let value_width = (148.0 + self.pane_padding[0] + self.pane_padding[1]) * self.scale;
                let width = stub * 3.0 + name_width + value_width + type_width + gap * 2.0;
                let x = (self.width - width - 6.0 * self.scale) / 2.0;
                let content_height = (rows.len() as f32 * 49.0 + 20.0
                    + self.button_padding[2] + self.button_padding[3]) * self.scale;
                let top = pane.y + pane.height + scroll - (10.0 + self.button_padding[2]) * self.scale
                    - (pane.height - content_height).max(0.0) / 2.0;
                let height = 45.0 * self.scale;
                list.push_clip(pane.rect());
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
                button(
                    list,
                    styles,
                    bundle.resolve("@logic.globals"),
                    Bounds::new(
                        self.width / 2.0 + 115.0 * self.scale,
                        8.0 * self.scale,
                        210.0 * self.scale,
                        64.0 * self.scale,
                    ),
                    self.scale,
                    false,
                );
            }
            Page::Canvas => unreachable!(),
        }
        button(
            list,
            styles,
            bundle.resolve("@back"),
            self.back(),
            self.scale,
            false,
        );
        list.reset();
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
fn update_rows<'a>(
    rows: &mut Vec<VariableRow>,
    values: impl Iterator<Item = &'a VarRef>,
    name: &impl Fn(&LogicObject) -> String,
) {
    let mut result = Vec::new();
    for value in values {
        let value = value.borrow();
        let text = if value.isobj {
            value
                .objval
                .as_ref()
                .map(name)
                .unwrap_or_else(|| "null".into())
        } else if (value.numval - java_round(value.numval) as f64).abs() < 0.00001 {
            java_round(value.numval).to_string()
        } else {
            java_double_string(value.numval)
        };
        let changed_ticks = match rows.iter().find(|row| row.name == value.name) {
            Some(row) if row.value != text => 12.0,
            Some(row) => row.changed_ticks,
            None => 0.0,
        };
        result.push(VariableRow {
            name: value.name.clone(),
            value: text,
            type_name: type_name(&value),
            type_color: type_color(&value),
            changed_ticks,
        });
    }
    *rows = result;
}
fn button(
    list: &mut DrawList,
    styles: &Styles,
    text: &str,
    bounds: Bounds,
    scale: f32,
    disabled: bool,
) {
    styles
        .get("defaultt")
        .drawable(if disabled { "disabled" } else { "up" })
        .unwrap()
        .draw(list, bounds, scale, 1.0);
    list.color = if disabled { Pal::GRAY } else { WHITE };
    list.text(
        text,
        [
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        ],
        scale,
        0.0,
        align::CENTER,
        FontKind::Default,
    );
}
