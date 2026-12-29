// Source: core/src/mindustry/logic/LogicDialog.java
// Source: core/src/mindustry/logic/GlobalVarsDialog.java
// Source: core/src/mindustry/logic/LCategory.java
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
        AssembleError, GlobalVars, LParser, LVar, LogicObject, ParseError, VarRef,
        logic_op::{java_double_string, java_round},
    },
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{icon_code, icon_font},
        icon_draw,
        logic::{
            CanvasAction, LCanvas,
            global_entries::{GlobalEntry, GlobalTable, VariableTable},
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
use std::{cell::RefCell, collections::HashSet, io, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub enum LogicDialogAction {
    Apply,
    SelectEffect(crate::ui::logic::StatementId),
    Sound(crate::ui::logic::l_canvas::SoundAction),
    CopyClipboard(String),
    LoadClipboard,
    SetTag(String),
    /// The enclosing game dialog controls pause/resume, not the executor view.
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
    Search,
}

pub struct LogicDialog {
    pub shown: bool,
    pub canvas: LCanvas,
    pub processor: Option<EntityId>,
    pub logic_unit_control: bool,
    pub clipboard_available: bool,
    pub variables: Vec<VariableRow>,
    pub globals: Rc<RefCell<Vec<GlobalEntry>>>,
    pub tag: String,
    pub in_editor: bool,
    /// Captured LogicBuild.showEditDialog(forceEditor) submission policy.
    pub force_editor_submission: bool,
    field_color: super::color_picker::ColorPicker,
    color_target: Option<(crate::ui::logic::StatementId, usize)>,
    processor_ref: Option<BuildingRef>,
    executor_vars: Vec<VarRef>,
    original: String,
    force_restart: bool,
    has_executor: bool,
    variables_scroll: Option<f32>,
    pane_padding: [f32; 4],
    button_padding: [f32; 4],
    variable_counter: f32,
    status_names: HashSet<String>,
    search_editor: Option<TextField>,
    name_editor: Option<TextField>,
    field_style: TextFieldStyle,
    page: Page,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
}
impl Default for LogicDialog {
    fn default() -> Self {
        Self {
            shown: false,
            canvas: LCanvas::default(),
            processor: None,
            logic_unit_control: true,
            clipboard_available: false,
            variables: Vec::new(),
            globals: Default::default(),
            tag: String::new(),
            in_editor: false,
            force_editor_submission: false,
            field_color: Default::default(),
            color_target: None,
            processor_ref: None,
            executor_vars: Vec::new(),
            original: String::new(),
            force_restart: false,
            has_executor: false,
            variables_scroll: None,
            pane_padding: [0.0; 4],
            button_padding: [0.0; 4],
            variable_counter: -1.0,
            status_names: HashSet::new(),
            search_editor: None,
            name_editor: None,
            field_style: TextFieldStyle::default(),
            page: Page::Canvas,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
        }
    }
}
impl LogicDialog {
    pub(crate) fn child_dialog_depth(&self) -> usize {
        if !self.shown {
            return 0;
        }
        match self.page {
            Page::Canvas => usize::from(self.field_color.shown),
            Page::Variables { globals: true, .. } if self.variables_scroll.is_some() => 2,
            Page::Edit | Page::Add { .. } | Page::Variables { .. } => 1,
            Page::Clear | Page::Rename => 0,
        }
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.canvas.cancel_native_repeat(field_id);
        for field in [&mut self.search_editor, &mut self.name_editor]
            .into_iter()
            .flatten()
        {
            field.cancel_native_repeat(field_id);
        }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.field_color.shown {
            return None;
        }
        match &self.page {
            Page::Canvas => self.canvas.focused_text_field_id(),
            Page::Add { .. } => self
                .search_editor
                .as_ref()
                .filter(|field| field.focused())
                .map(TextField::instance_id),
            Page::Rename => self
                .name_editor
                .as_ref()
                .filter(|field| field.focused())
                .map(TextField::instance_id),
            _ => None,
        }
    }

    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.pane_padding = assets.drawable_padding("pane").map(|p| p * self.scale);
        self.button_padding = assets.drawable_padding("button").map(|p| p * self.scale);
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
        self.field_color.resize(width, height, scale);
        self.width = width;
        self.height = height;
        self.scale = scale;
        let bottom = if self.portrait() { 142.0 } else { 74.0 } * scale;
        self.canvas.resize(
            Bounds::new(0.0, bottom, width, height - bottom),
            [width, height],
            scale,
        );
    }
    pub fn show(&mut self, code: &str, privileged: bool) -> Result<(), ParseError> {
        self.show_without_executor(code, privileged, LParser::new(code, privileged))
    }
    pub fn show_script(
        &mut self,
        code: &str,
        privileged: bool,
        globals: &GlobalVars,
    ) -> Result<(), ParseError> {
        self.globals = globals.entries.clone();
        self.canvas.effect_entries = globals.logic_fx.clone();
        self.show_without_executor(code, privileged, LParser::with_globals(code, privileged, globals))
    }
    fn show_without_executor(
        &mut self,
        code: &str,
        privileged: bool,
        parser: LParser,
    ) -> Result<(), ParseError> {
        self.force_editor_submission = false;
        let result = self.show_parsed(code, privileged, parser);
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
        self.status_names = status_names;
        self.canvas.privileged = privileged;
        self.canvas.scroll = 0.0;
        self.original = code.into();
        self.force_restart = false;
        self.page = Page::Canvas;
        self.variable_counter = -1.0;
        self.variables_scroll = None;
        self.pressed = None;
        self.shown = true;
        result
    }
    pub fn show_processor(
        &mut self,
        reference: BuildingRef,
        world: &World,
        units: &crate::entities::UnitWorld,
    ) -> Result<(), ParseError> {
        self.force_editor_submission = false;
        let LogicState::Processor(processor) =
            super::building_view::logic_state(world, units, &reference)
        else {
            unreachable!()
        };
        let privileged = world
            .resolve_block(&world.resolve_building_ref(units, &reference, None).block)
            .privileged;
        let parser = LParser::with_globals(&processor.code, privileged, &world.processors.globals);
        self.canvas.effect_entries = world.processors.globals.logic_fx.clone();
        let result = self.show_parsed(&processor.code, privileged, parser);
        self.processor = Some(reference.current_id());
        self.processor_ref = Some(reference);
        self.executor_vars = processor.executor.vars.clone();
        self.has_executor = !processor.executor.vars.is_empty();
        self.tag = processor.tag.clone().unwrap_or_default();
        self.logic_unit_control = world.processors.rules.logic_unit_control;
        self.canvas.logic_unit_build = world.processors.rules.logic_unit_build;
        self.canvas.logic_unit_deconstruct = world.processors.rules.logic_unit_deconstruct;
        self.globals = world.processors.globals.entries.clone();
        result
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
            Object::Bytes(LogicBlock::compress(code.as_bytes(), &links)?),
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
            Object::Bytes(LogicBlock::compress(code.as_bytes(), &links)?),
        )))
    }
    pub fn apply_to_processor(
        &mut self,
        world: &mut World,
        rules: &Rules,
    ) -> Result<bool, LogicDialogError> {
        self.begin_hidden();
        let changed = if let Some((id, configuration)) = self.pending_configuration(world)? {
            LogicRuntime::configure(id, &configuration, world, rules)?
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
        self.search_editor = None;
        self.page = Page::Add {
            position,
            scroll: 0.0,
        };
    }
    pub fn showing_variables(&self) -> bool {
        matches!(self.page, Page::Variables { globals: false, .. })
            || self.variables_scroll.is_some()
                && matches!(self.page, Page::Variables { globals: true, .. })
    }
    pub fn update(&mut self, delta_ticks: f32) {
        self.canvas.update(delta_ticks);
    }
    pub fn set_global_entries(&mut self, entries: Vec<GlobalEntry>) {
        self.globals = Rc::new(RefCell::new(entries));
    }

    /// No editor-side execution is performed. The rows reference the same
    /// processor variables the running world's LExecutor owns.
    pub fn refresh_world_variables(&mut self, world: &World, units: &UnitWorld, delta_ticks: f32) {
        if !self.showing_variables() {
            return;
        }
        for row in &mut self.variables {
            row.changed_ticks = (row.changed_ticks - delta_ticks).max(0.0);
        }
        let first = self.variable_counter < 0.0;
        self.variable_counter += delta_ticks;
        if !first && self.variable_counter < 15.0 {
            // Type badges are live; only the value labels use a 15-tick period.
            let values = self.executor_vars.iter().filter(|var| !var.borrow().constant);
            for (row, var) in self.variables.iter_mut().zip(values) {
                let var = var.borrow();
                row.type_name = type_name(&var);
                row.type_color = type_color(&var);
            }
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

    fn global_table(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> GlobalTable {
        GlobalTable::measure(
            &self.globals.borrow(), bundle, self.width, self.scale, self.pane_padding, metrics,
        )
    }

    fn variable_table(&self, metrics: &impl TextMetrics) -> VariableTable {
        VariableTable::measure(
            &self.variables, self.scale, self.pane_padding, self.button_padding, metrics,
        )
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
        let local = matches!(self.page, Page::Variables { globals: false, .. });
        Bounds::new(
            self.width / 2.0 - (if local { 210.0 } else { 105.0 }) * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn globals_button(&self) -> Bounds {
        Bounds::new(self.width / 2.0, 8.0 * self.scale, 210.0 * self.scale, 64.0 * self.scale)
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            self.width * 0.05,
            82.0 * self.scale,
            self.width * 0.9,
            self.height - 150.0 * self.scale,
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
            self.width / 2.0 - 155.0 * self.scale,
            pane.y + pane.height - 46.0 * self.scale,
            350.0 * self.scale,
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
        let x = self.width / 2.0 - 195.0 * self.scale;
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
        // Categories are created on the first matching registration, so the
        // first displayed and Enter-selected instruction are always the same.
        let mut categories = Vec::new();
        for spec in &available {
            let category = statement_editor::category(spec.opcode);
            if !categories.contains(&category) {
                categories.push(category);
            }
        }
        for category in categories {
            let statements = available
                .iter()
                .filter(|spec| statement_editor::category(spec.opcode) == category);
            y -= 36.0 * self.scale;
            headings.push((
                category,
                Bounds::new(x, y, 390.0 * self.scale, 36.0 * self.scale),
            ));
            let mut column = 0;
            for spec in statements {
                options.push((
                    spec.opcode,
                    Bounds::new(
                        x + column as f32 * 130.0 * self.scale,
                        y - 50.0 * self.scale,
                        130.0 * self.scale,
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
                    if (*hit != Hit::Paste || self.clipboard_available)
                        && has(self.menu_button(index, options.len()))
                    {
                        return Some(*hit);
                    }
                }
            }
            Page::Clear if has(self.menu_button(1, 2)) => return Some(Hit::ConfirmClear),
            Page::Rename if has(self.menu_button(1, 2)) => return Some(Hit::ConfirmName),
            Page::Add { .. } => {
                if has(self.search_bounds()) {
                    return Some(Hit::Search);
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
            && has(self.globals_button())
        {
            return Some(Hit::Globals);
        }
        None
    }
    fn back_action(&mut self) -> Option<LogicDialogAction> {
        match self.page {
            Page::Canvas => Some(LogicDialogAction::Apply),
            Page::Variables { globals: true, .. } if self.variables_scroll.is_some() => {
                self.page = Page::Variables {
                    globals: false,
                    scroll: self.variables_scroll.take().unwrap(),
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
            Hit::Variables => {
                self.page = Page::Variables {
                    globals: !self.has_executor || self.in_editor,
                    scroll: 0.0,
                };
                if self.has_executor && !self.in_editor {
                    self.variables.clear();
                    self.variable_counter = -1.0;
                    return Some(LogicDialogAction::VariablesShown(true));
                }
            }
            Hit::Globals => {
                let Page::Variables { scroll, .. } = self.page else { unreachable!() };
                self.variables_scroll = Some(scroll);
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
            Hit::Search => {}
        }
        None
    }
    pub fn input(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Option<LogicDialogAction> {
        if self.field_color.shown {
            if let Some(color) = self.field_color.input(event) {
                let (statement, field) = self.color_target.take().unwrap();
                let hex = color.to_string();
                let count = if color.a >= 1.0 { 6 } else { 8 };
                self.canvas
                    .choose(statement, field, &format!("%{}", &hex[..count]));
            }
            if !self.field_color.shown {
                self.color_target = None;
            }
            return None;
        }
        self.prepare(metrics);
        if let UiInput::PointerMoved { x, y } = &event {
            self.pointer = [*x, *y];
        }
        if matches!(self.page, Page::Canvas) && self.canvas.has_popup() {
            return match self.canvas.input(event, metrics) {
                Some(CanvasAction::Sound(action)) => Some(LogicDialogAction::Sound(action)),
                _ => None,
            };
        }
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
            UiInput::KeyEscape => return self.back_action(),
            UiInput::PointerDown => {
                self.pressed = self.hit(bundle);
                if self.pressed.is_some() && self.pressed != Some(Hit::Search) {
                    return None;
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed.is_some() && pressed != Some(Hit::Search) && pressed == self.hit(bundle)
                {
                    return self.activate(pressed.unwrap());
                }
                if pressed.is_some() && pressed != Some(Hit::Search) {
                    return None;
                }
            }
            UiInput::KeyEnter
            | UiInput::TextField(TextFieldInput::KeyDown {
                key: TextFieldKey::Enter,
                ..
            }) => {
                if matches!(self.page, Page::Clear) {
                    // The native confirmation dialog accepts Enter as its default action.
                    return self.activate(Hit::ConfirmClear);
                } else if let Page::Add { .. } = &self.page {
                    if !self.search_editor.as_ref().unwrap().text_utf16().is_empty() {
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
                    Page::Variables { globals: true, .. } => self.global_table(bundle, metrics).height,
                    Page::Variables { globals: false, .. } => self.variable_table(metrics).height,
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
                    CanvasAction::Color(id, field) => {
                        let value = &self.canvas.statement(id).statement.fields[field];
                        let mut current = Pal::ACCENT;
                        // LStatement.col deliberately keeps accent for an invalid color literal.
                        if let Some(hex) = value.strip_prefix('%') {
                            if let Ok(color) = Color::value_of(hex) {
                                current = color;
                            }
                        }
                        self.color_target = Some((id, field));
                        self.field_color.show(current, true);
                    }
                    CanvasAction::SelectEffect(id) => {
                        return Some(LogicDialogAction::SelectEffect(id));
                    }
                    CanvasAction::Sound(action) => return Some(LogicDialogAction::Sound(action)),
                    CanvasAction::TextField(commands) => {
                        return Some(LogicDialogAction::TextField(commands));
                    }
                    CanvasAction::TextError(error) => {
                        return Some(LogicDialogAction::TextError(error));
                    }
                }
            }
        } else {
            let editor = match self.page {
                Page::Add { .. } => self.search_editor.as_mut(),
                Page::Rename => self.name_editor.as_mut(),
                _ => None,
            };
            if let Some(editor) = editor {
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
                        TextFieldCommand::Typed(_) => None,
                        TextFieldCommand::TraverseFocus { .. } => {
                            Some(TextFieldCommand::OnscreenKeyboard(false))
                        }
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
            if !self.canvas.has_popup() {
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
            if self.canvas.has_popup() {
                self.canvas.draw(list, bundle, styles, metrics);
            }
            if self.field_color.shown {
                self.field_color.draw(list, bundle, styles);
            }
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
                        *hit == Hit::Paste && !self.clipboard_available,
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
                let pane = self.pane();
                let s = self.scale;
                let [left, right, top, bottom] = self.button_padding;
                list.color = WHITE;
                list.nine_patch("button", [
                    self.width / 2.0 - 195.0 * s - left, pane.y - bottom,
                    390.0 * s + left + right, pane.height + top + bottom,
                ], s);
                icon_draw::centered(list, icon_code("zoom").unwrap(), [
                    search_bounds.x - 24.0 * s, search_bounds.y + search_bounds.height / 2.0,
                ]);
                let editor = self.search_editor.as_mut().unwrap();
                editor.message_text = Some(bundle.resolve("@players.search").into());
                editor.draw(list, metrics, 1.0);
                list.push_clip([pane.x, pane.y, pane.width, search_bounds.y - pane.y]);
                let (options, headings, _) = self.catalog(bundle);
                for (category, bounds) in headings {
                    let icon = match category {
                        "io" => "logicSmall",
                        "block" => "effectSmall",
                        "operation" => "settingsSmall",
                        "control" => "rotateSmall",
                        "unit" => "unitsSmall",
                        "world" => "terrainSmall",
                        _ => unreachable!(),
                    };
                    let y = bounds.y + bounds.height / 2.0 - 2.5 * s;
                    let text = bundle.get(&format!("lcategory.{category}")).unwrap_or(category);
                    let x = bounds.x + 30.0 * s;
                    list.color = Pal::DARKISH_GRAY;
                    list.glyph_region_fit(icon_code(icon).unwrap(), icon_font(icon), [
                        bounds.x + 5.0 * s, y - 7.5 * s, 15.0 * s, 15.0 * s,
                    ]);
                    list.text(
                        text,
                        [x, y],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    let line_x = x + metrics.width(text, FontKind::Default, s) + 10.0 * s;
                    list.rect(line_x, y - 2.5 * s, bounds.x + bounds.width - line_x - 5.0 * s, 5.0 * s);
                }
                for (opcode, bounds) in options {
                    let state = if self.pressed == Some(Hit::Instruction(opcode)) {
                        "down"
                    } else if bounds.contains(self.pointer[0], self.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    };
                    styles
                        .get("flatt")
                        .drawable(state)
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
            Page::Variables { globals: true, scroll } => {
                self.global_table(bundle, metrics).draw(
                    list, &self.globals.borrow(), bundle, self.pane(), *scroll,
                );
            }
            Page::Variables { globals: false, scroll } => {
                self.variable_table(metrics).draw(list, &self.variables, self.pane(), *scroll);
                button(
                    list, styles, bundle.resolve("@logic.globals"), self.globals_button(),
                    self.scale, false,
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
        Some(LogicObject::Block(_) | LogicObject::Content { .. }) => "content",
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
