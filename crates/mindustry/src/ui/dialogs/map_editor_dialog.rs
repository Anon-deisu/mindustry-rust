// Source: core/src/mindustry/editor/MapEditorDialog.java
// Source: core/src/mindustry/editor/MapView.java
use super::{
    color_picker::ColorPicker,
    map_generate_dialog::{GenerateCommand, MapGenerateDialog, button},
};
use crate::{
    arc::{
        graphics::Color, math::{Mathf, Vec2, geom::Geometry},
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldStyle},
    },
    ctype::ContentRef,
    content::Blocks,
    core::World,
    core::runtime_context::UnitFrameContext,
    editor::{EditorTool, MapEditor, editor_tool::line_tiles},
    entities::{CombatWorld, UnitCombatAccess},
    game::{Rules, RulesRef, State},
    graphics::draw::{DrawList, FontKind, align},
    input::{Binding, InputState, Key, KeyBindings},
    io::type_io::Object,
    maps::Map,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
        grid_image::GridImage,
    },
    world::blocks::environment::{CharacterOverlay, RuneOverlay, runtime::EnvironmentBlock},
};
use std::{collections::HashSet, rc::Rc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorCommand {
    Resize,
    SectorGenerate,
    Info,
    Waves,
    Locales,
    Assets,
    Save,
    ToggleGrid,
    Import,
    ImportMap,
    ImportFile,
    ImportImage,
    LoadMap(usize),
    Export,
    ExportFile,
    ExportImage,
    EditInGame,
    Playtest,
    Exit,
    CopyFilters,
    PasteFilters,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Hit {
    Info,
    Resize,
    SectorGenerate,
    Menu,
    Back,
    Save,
    Generate,
    Import,
    Export,
    EditInGame,
    Playtest,
    Exit,
    CancelExit,
    ConfirmExit,
    Undo,
    Redo,
    Tool(EditorTool),
    Mode(i32),
    Brush,
    Team(u8),
    Block(ContentRef),
    Grid,
    Floor,
    Terrain,
    Buildings,
    Rotate,
    Center,
    Color,
    Search,
}

pub struct MapEditorDialog {
    pub shown: bool,
    pub editor: MapEditor,
    renderer: crate::editor::editor_renderer::EditorRenderer,
    rendered_map: Rc<crate::editor::editor_renderer::EditorDraw>,
    pub generate: MapGenerateDialog,
    pub sector_generate: crate::editor::sector_generate_dialog::SectorGenerateDialog,
    pub map_load: crate::editor::map_load_dialog::MapLoadDialog,
    pub locales: crate::editor::map_locales_dialog::MapLocalesDialog,
    pub assets: crate::editor::map_assets_dialog::MapAssetsDialog,
    pub objectives: crate::editor::map_objectives_dialog::MapObjectivesDialog,
    pub resize_dialog: crate::editor::map_resize_dialog::MapResizeDialog,
    pub processors: crate::editor::map_processors_dialog::MapProcessorsDialog,
    pub info: crate::editor::map_info_dialog::MapInfoDialog,
    pub info_rules: super::custom_rules_dialog::CustomRulesDialog,
    pub info_generate: MapGenerateDialog,
    pub saved: bool,
    pub menu_shown: bool,
    exit_confirmation: bool,
    pub tool: EditorTool,
    pub color_picker: ColorPicker,
    pub zoom: f32,
    pub offset: [f32; 2],
    desktop_view: Option<Bounds>,
    pub grid: bool,
    brush_polygons: [Vec<Vec2>; MapEditor::BRUSH_SIZES.len()],
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    view_mouse: [f32; 2],
    pressed: Option<Hit>,
    drawing: bool,
    canvas_buttons: HashSet<Key>,
    drag_pointer: Option<[f32; 2]>,
    tap_center: Option<[f32; 2]>,
    last_tool: Option<EditorTool>,
    tool_modes: [i32; EditorTool::ALL.len()],
    tool_popup: Option<EditorTool>,
    right_tool_press: Option<EditorTool>,
    last_saved_rules: Option<RulesRef>,
    start: (i32, i32),
    last: (i32, i32),
    search: String,
    focused: Option<Hit>,
    block_scroll: f32,
    view_scroll_focus: bool,
    shortcut_event_consumed: bool,
    color_block: Option<crate::ctype::ContentRef>,
    character_field: Option<(ContentRef, TextField)>,
}
impl MapEditorDialog {
    pub fn new(stone: ContentRef) -> Self {
        Self {
            shown: false,
            editor: MapEditor::new(stone),
            renderer: Default::default(),
            rendered_map: Rc::new(Default::default()),
            generate: MapGenerateDialog::default(),
            sector_generate: crate::editor::sector_generate_dialog::SectorGenerateDialog::default(),
            map_load: crate::editor::map_load_dialog::MapLoadDialog::default(),
            locales: crate::editor::map_locales_dialog::MapLocalesDialog::default(),
            assets: crate::editor::map_assets_dialog::MapAssetsDialog::default(),
            objectives: crate::editor::map_objectives_dialog::MapObjectivesDialog::default(),
            resize_dialog: crate::editor::map_resize_dialog::MapResizeDialog::default(),
            processors: crate::editor::map_processors_dialog::MapProcessorsDialog::default(),
            info: crate::editor::map_info_dialog::MapInfoDialog::default(),
            info_rules: super::custom_rules_dialog::CustomRulesDialog::new(false),
            info_generate: MapGenerateDialog::new(false),
            saved: true,
            menu_shown: false,
            exit_confirmation: false,
            tool: EditorTool::Zoom,
            color_picker: ColorPicker::default(),
            zoom: 1.0,
            offset: [0.0; 2],
            desktop_view: None,
            grid: false,
            brush_polygons: std::array::from_fn(|index| {
                let size = MapEditor::BRUSH_SIZES[index];
                let fraction = size % 1.0;
                Geometry::pixel_circle_with(size, |radius, x, y| {
                    Mathf::dst(x as f32, y as f32, radius - fraction, radius - fraction)
                        <= size - 0.5
                })
            }),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0; 2],
            view_mouse: [0.0; 2],
            pressed: None,
            drawing: false,
            canvas_buttons: HashSet::new(),
            drag_pointer: None,
            tap_center: None,
            last_tool: None,
            tool_modes: [-1; EditorTool::ALL.len()],
            tool_popup: None,
            right_tool_press: None,
            last_saved_rules: None,
            start: (0, 0),
            last: (0, 0),
            search: String::new(),
            focused: None,
            block_scroll: 0.0,
            view_scroll_focus: true,
            shortcut_event_consumed: false,
            color_block: None,
            character_field: None,
        }
    }
}
impl MapEditorDialog {
    pub fn show(&mut self) {
        self.shown = true;
        // shown(this::build) recreates the palette and its fields, but reuses MapView.
        self.search.clear();
        self.block_scroll = 0.0;
        self.focused = None;
        self.character_field = None;
        self.view_scroll_focus = true;
        self.menu_shown = false;
        self.exit_confirmation = false;
        self.saved = true;
        self.tool_popup = None;
        self.right_tool_press = None;
        self.editor.clear_op();
    }
    /// The editInGame caller transfers the original Rules before installing its
    /// editor-mode copy; resumeEditing restores this same rules object.
    pub fn preserve_rules_for_edit_in_game(&mut self, rules: RulesRef) {
        self.last_saved_rules = Some(rules);
    }

    pub fn resume_editing(
        &mut self,
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        frame.set_state(world, access, combat, State::Menu)?;
        // Source shownWithMap suppresses beginEdit(200, 200). show() here only
        // resets dialog/history state and leaves the canonical world untouched.
        self.show();
        frame.state.rules = match self.last_saved_rules.take() {
            Some(rules) => rules,
            None => RulesRef::new(Rules::default()),
        };
        access.world.rules = frame.state.rules.clone();
        world.processors.rules = frame.state.rules.clone();
        self.saved = false;
        self.renderer.request_recache();
        Ok(())
    }

    pub fn begin_edit(&mut self, world: &mut World) {
        let stone = world.block_ref(Blocks::STONE);
        self.editor.begin_edit(world, 200, 200, stone);
        self.show();
    }
    pub fn begin_edit_map(
        &mut self,
        world: &mut World,
        source: crate::io::map_io::EditorMap,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let stone = world.block_ref(Blocks::STONE);
        self.editor
            .begin_edit_map(world, source, stone, combat, access, frame)
    }
    pub fn center(&mut self) {
        self.offset = [0.0; 2];
    }
    fn update_scroll_focus(&mut self, world: &World) {
        // ScrollPane.enter requests scroll. MapEditorDialog returns it to the
        // view on exit, including when a dialog or a layout change moves the pane.
        let [x, y] = self.pointer;
        let pane = self.palette_bounds(world);
        self.view_scroll_focus = !(x >= pane.x && x < self.width
            && y >= pane.y && y < pane.y + pane.height);
    }
    pub fn sync_view_pointer(&mut self, pointer: [f32; 2], world: &World) {
        // Scene.act updates hover, but enter/exit do not move MapView's brush.
        self.pointer = pointer;
        self.update_scroll_focus(world);
    }
    pub fn set_tool(&mut self, tool: EditorTool) {
        self.tool = tool;
    }
    pub fn mode(&self) -> i32 {
        self.tool_modes[self.tool as usize]
    }
    pub fn has_field_focus(&self) -> bool {
        self.focused == Some(Hit::Search) || self.character_field_id().is_some()
    }
    pub fn character_field_id(&self) -> Option<u64> {
        self.character_field.as_ref()
            .filter(|(block, field)| block == &self.editor.draw_block && field.focused())
            .map(|(_, field)| field.instance_id())
    }
    pub fn cancel_character_repeat(&mut self, id: u64) {
        if let Some((_, field)) = &mut self.character_field {
            field.cancel_native_repeat(id);
        }
    }
    fn character_overlay(&self, world: &World) -> bool {
        let block = &self.editor.draw_block;
        world.resolve_block(block).editor_configurable && world.environment.is_glyph_overlay(block)
    }
    fn color_config(&self, world: &World) -> bool {
        matches!(
            world.environment.definitions.get(&self.editor.draw_block.object_id()).map(|definition| definition.borrow()).as_deref(),
            Some(EnvironmentBlock::ColoredFloor(_) | EnvironmentBlock::ColoredWall(_))
        )
    }
    fn palette_bounds(&self, world: &World) -> Bounds {
        let s = self.scale;
        let config_height = if self.character_overlay(world) {
            44.0
        } else if self.desktop_view.is_some() && self.color_config(world) {
            64.0
        } else {
            0.0
        };
        let top = self.height - (100.0 + config_height) * s;
        if let Some(view) = self.desktop_view {
            // The team buttons are in the tool column. The pane extends to
            // the bottom of the remaining column, with its knob on the right.
            Bounds::new(view.x + view.width, 0.0, 300.0 * s, top)
        } else {
            Bounds::new(self.width - 302.0 * s, 128.0 * s, 300.0 * s, top - 128.0 * s)
        }
    }
    fn palette_scroll_limit(&self, count: usize, pane: Bounds) -> f32 {
        let height = count.div_ceil(6) as f32 * 50.0 * self.scale;
        (height - pane.height).max(0.0)
    }
    fn control_contains(&self, hit: &Hit, bounds: Bounds, world: &World) -> bool {
        let [x, y] = self.pointer;
        bounds.contains(x, y)
            && (!matches!(hit, Hit::Block(_)) || self.palette_bounds(world).contains(x, y))
    }
    fn prepare_character_field(
        &mut self, world: &World, metrics: &impl TextMetrics, styles: &Styles,
        assets: &impl crate::ui::menu_builder::MenuAssetSource,
    ) {
        if !self.character_overlay(world) {
            self.character_field = None;
            return;
        }
        let selected = &self.editor.draw_block;
        if self.character_field.as_ref().is_none_or(|(block, _)| block != selected) {
            let block = world.resolve_block(selected);
            let definition = world.environment.definitions[&selected.object_id()].borrow();
            let field = match &*definition {
                EnvironmentBlock::CharacterOverlay(_) => {
                    let value = CharacterOverlay::editor_value(block);
                    let mut field = TextField::new(&value.to_string(), metrics);
                    field.max_length = 1;
                    field.set_validator(Some(Rc::new(|text| {
                        String::from_utf16(text).is_ok_and(|value| CharacterOverlay::valid_editor_input(&value))
                    })));
                    field
                }
                EnvironmentBlock::RuneOverlay(_) => {
                    let value = RuneOverlay::editor_value(block);
                    let mut field = TextField::new(&value.to_string(), metrics);
                    field.set_validator(Some(Rc::new(|text| {
                        String::from_utf16(text).is_ok_and(|value| RuneOverlay::valid_editor_input(&value))
                    })));
                    field
                }
                _ => unreachable!(),
            };
            self.character_field = Some((selected.clone(), field));
        }
        let s = self.scale;
        let pane = self.palette_bounds(world);
        let (_, field) = self.character_field.as_mut().unwrap();
        field.scale = s;
        field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        field.set_bounds(Bounds::new(pane.x + 75.0 * s, self.height - 142.0 * s,
            150.0 * s, 40.0 * s), metrics);
    }
    pub fn input_character_field(
        &mut self, event: &UiInput, pointer: [f32; 2], world: &mut World,
        metrics: &impl TextMetrics, styles: &Styles, assets: &impl crate::ui::menu_builder::MenuAssetSource,
    ) -> Option<Vec<TextFieldCommand>> {
        self.prepare_character_field(world, metrics, styles, assets);
        let (block, field) = self.character_field.as_mut()?;
        if matches!(event, UiInput::PointerDown) {
            self.pointer = pointer;
            let [x, y] = pointer;
            field.input(&UiInput::PointerMoved { x, y }, metrics);
        }
        let response = field.input(event, metrics);
        if matches!(event, UiInput::PointerDown) {
            if response.handled {
                self.focused = None;
            } else {
                field.set_focused(false);
            }
        }
        if response.changed && field.is_valid() {
            let value = field.text().unwrap();
            let definition = world.environment.definitions[&block.object_id()].borrow();
            let base = world.blocks.resolve_mut(block);
            match &*definition {
                EnvironmentBlock::CharacterOverlay(_) => CharacterOverlay::editor_input(base, value.chars().next().unwrap()),
                EnvironmentBlock::RuneOverlay(_) => RuneOverlay::editor_input(base, &value),
                _ => unreachable!(),
            }
        }
        if !response.handled {
            return None;
        }
        if let UiInput::PointerMoved { x, y } = event {
            self.pointer = [*x, *y];
        }
        let mut commands = Vec::new();
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {}
                TextFieldCommand::TraverseFocus { .. } => {
                    field.set_focused(false);
                    self.focused = Some(Hit::Search);
                }
                command => commands.push(command),
            }
        }
        Some(commands)
    }
    pub fn draw_character_field(
        &mut self, list: &mut DrawList, world: &World, metrics: &impl TextMetrics,
        styles: &Styles, assets: &impl crate::ui::menu_builder::MenuAssetSource,
    ) {
        self.prepare_character_field(world, metrics, styles, assets);
        if let Some((_, field)) = &mut self.character_field {
            list.color = WHITE;
            field.draw(list, metrics, 1.0);
            list.reset();
        }
    }
    pub fn has_child_dialog(&self) -> bool {
        self.exit_confirmation || self.menu_shown || self.generate.shown || self.sector_generate.shown
            || self.map_load.shown || self.map_load.import_shown || self.map_load.export_shown
            || self.locales.active() || self.assets.shown || self.objectives.shown
            || self.resize_dialog.shown || self.processors.shown || self.info.shown
            || self.info_rules.shown || self.info_generate.shown || self.color_picker.shown
    }
    pub fn has_view_scroll_focus(&self) -> bool {
        self.view_scroll_focus
    }
    pub fn consume_shortcut_event(&mut self) {
        self.shortcut_event_consumed = true;
    }
    pub fn take_shortcut_event_consumed(&mut self) -> bool {
        std::mem::take(&mut self.shortcut_event_consumed)
    }
    /// Called at the original dialog update slot when it has keyboard focus.
    pub fn do_input(
        &mut self,
        input: &InputState,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Vec<EditorCommand>> {
        let control = if cfg!(target_os = "macos") {
            input.pressed(Key::Sym)
        } else {
            input.pressed(Key::ControlLeft) || input.pressed(Key::ControlRight)
        };
        if control {
            let numbers = [
                Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5,
                Key::Num6, Key::Num7, Key::Num8, Key::Num9,
            ];
            for (index, key) in numbers.iter().take(self.tool.modes().len()).enumerate() {
                if input.tapped(*key) {
                    self.tool_modes[self.tool as usize] = index as i32;
                }
            }
        } else {
            for tool in EditorTool::ALL {
                if input.tapped(tool.key()) {
                    self.set_tool(tool);
                    break;
                }
            }
        }

        if input.tapped(Key::Escape) && !self.menu_shown {
            self.menu_shown = true;
        }
        if input.tapped(Key::R) {
            self.editor.rotation = self.editor.rotation.wrapping_add(1).rem_euclid(4);
        }
        if input.tapped(Key::E) {
            self.editor.rotation = self.editor.rotation.wrapping_sub(1).rem_euclid(4);
        }

        let mut commands = Vec::new();
        if control {
            if input.tapped(Key::Z) {
                if input.pressed(Key::ShiftLeft) || input.pressed(Key::ShiftRight) {
                    self.editor.redo(world, combat, access, frame)?;
                } else {
                    self.editor.undo(world, combat, access, frame)?;
                }
            }
            if input.tapped(Key::Y) {
                self.editor.redo(world, combat, access, frame)?;
            }
            if input.tapped(Key::S) {
                commands.push(EditorCommand::Save);
            }
            if input.tapped(Key::G) {
                commands.push(EditorCommand::ToggleGrid);
            }
        }
        Ok(commands)
    }
    /// MapView.act receives the scene's actual focus state and Time.delta ticks.
    /// Pointer input requests scroll focus; leaving the view does not clear it.
    pub fn act_view(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        time_delta: f32,
        keyboard_focus_none: bool,
        has_field: bool,
        scroll_focused: bool,
        console_shown: bool,
    ) {
        if keyboard_focus_none || (!has_field && !input.pressed(Key::ControlLeft)) {
            let ax = input.axis(bindings, Binding::MoveX);
            let ay = input.axis(bindings, Binding::MoveY);
            self.offset[0] -= ax * 15.0 * time_delta / self.zoom;
            self.offset[1] -= ay * 15.0 * time_delta / self.zoom;
        }
        if input.tapped(Key::ShiftLeft) || input.tapped(Key::AltLeft) {
            self.last_tool = Some(self.tool);
            self.tool = EditorTool::Pick;
        }
        if input.released(Key::ShiftLeft) || input.released(Key::AltLeft) {
            if let Some(tool) = self.last_tool.take() {
                self.tool = tool;
            }
        }
        if !scroll_focused {
            return;
        }
        if !console_shown {
            self.zoom += input.axis(bindings, Binding::Zoom) / 10.0 * self.zoom;
        }
        self.zoom = self.zoom.clamp(0.2, 20.0);
    }
    pub fn hide_completed(&mut self) {
        self.editor.clear_op();
        self.shown = false;
        self.character_field = None;
        self.pressed = None;
        self.drawing = false;
        self.canvas_buttons.clear();
        self.drag_pointer = None;
        self.tap_center = None;
        if let Some(tool) = self.last_tool.take() {
            self.set_tool(tool);
        }
        self.menu_shown = false;
        self.exit_confirmation = false;
        self.tool_popup = None;
        self.right_tool_press = None;
    }
    pub fn saved_map(&mut self, map: &Map) {
        self.editor.tags = map.tags.clone();
        self.saved = true;
        self.menu_shown = false;
    }
    pub fn validate_save(&self, maps: &[Map]) -> Result<(), String> {
        let name = self
            .editor
            .tags
            .get("name")
            .map_or("", String::as_str)
            .trim();
        if name.is_empty() {
            return Err("@editor.save.noname".into());
        }
        if maps
            .iter()
            .any(|map| map.name().eq_ignore_ascii_case(name) && !map.custom && !map.workshop)
        {
            return Err("@editor.save.overwrite".into());
        }
        Ok(())
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32, mobile: bool) {
        self.desktop_view = (!mobile).then(|| {
            // MapEditorDialog.build: the separator spans 3 * 58 + 3. The
            // six-column pane includes the 12px smallPane scroll knob.
            // Table rounds element X and width separately.
            let left = (3.0 * 58.0 + 3.0) * scale;
            let right = (6.0 * 50.0 + 12.0) * scale;
            Bounds::new(left.round(), 0.0, (width - left - right).max(0.0).round(), height)
        });
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.generate.resize(width, height, scale);
        self.sector_generate.resize(width, height, scale);
        self.map_load.resize(width, height, scale);
        self.locales.resize(width, height, scale);
        self.assets.resize(width, height, scale);
        self.objectives.resize(width, height, scale);
        self.resize_dialog.resize(width, height, scale);
        self.processors.resize(width, height, scale);
        self.info.resize(width, height, scale);
        self.info_rules.resize(width, height, scale);
        self.info_generate.resize(width, height, scale);
        self.color_picker.resize(width, height, scale);
    }
    pub fn view_bounds(&self) -> Bounds {
        if let Some(view) = self.desktop_view {
            return view;
        }
        Bounds::new(
            122.0 * self.scale,
            74.0 * self.scale,
            self.width - 430.0 * self.scale,
            self.height - 74.0 * self.scale,
        )
    }
    fn map_size(&self, view: Bounds, world: &World) -> (f32, f32) {
        let width = view.width.min(view.height) * self.zoom;
        let height = width * (1.0 / (world.width() as f32 / world.height() as f32));
        (width, height)
    }
    pub fn map_bounds(&self, world: &World) -> Bounds {
        let view = self.view_bounds();
        let (width, height) = self.map_size(view, world);
        Bounds::new(
            view.x + view.width / 2.0 + self.offset[0] * self.zoom - width / 2.0,
            view.y + view.height / 2.0 + self.offset[1] * self.zoom - height / 2.0,
            width,
            height,
        )
    }
    fn project(&self, world: &World) -> (i32, i32) {
        let view = self.view_bounds();
        self.project_view_point(world, self.pointer[0] - view.x, self.pointer[1] - view.y)
    }
    /// Original MapView.project coordinates are local to the view. The
    /// editInGame caller deliberately passes Core.graphics' midpoint directly.
    pub fn project_view_point(&self, world: &World, x: f32, y: f32) -> (i32, i32) {
        let view = self.view_bounds();
        let (width, height) = self.map_size(view, world);
        let x = (x - view.width / 2.0 + width / 2.0 - self.offset[0] * self.zoom)
            / width * world.width() as f32;
        let y = (y - view.height / 2.0 + height / 2.0 - self.offset[1] * self.zoom)
            / height * world.height() as f32;
        let half = if world.resolve_block(&self.editor.draw_block).size % 2 == 0
            && self.tool != EditorTool::Eraser
        {
            0.5
        } else {
            0.0
        };
        (
            (x - half) as i32,
            (y - half) as i32,
        )
    }
    fn brush_bounds(&self) -> Bounds {
        if let Some(view) = self.desktop_view {
            let width = 154.0 * self.scale;
            return Bounds::new(((view.x - width) / 2.0).round(),
                self.height - (397.0 * self.scale).round(), width.round(), (42.0 * self.scale).round());
        }
        Bounds::new(2.0 * self.scale, 119.0 * self.scale, 116.0 * self.scale, 42.0 * self.scale)
    }
    fn drag_brush(&mut self) {
        let bounds = self.brush_bounds();
        // Slider.calculatePositionAndValue uses the two 4px insets and the 29px knob.
        let fraction = (self.pointer[0] - bounds.x - 18.5 * self.scale)
            / (bounds.width - 37.0 * self.scale);
        let last = (MapEditor::BRUSH_SIZES.len() - 1) as f32;
        self.editor.brush_size = MapEditor::BRUSH_SIZES[(fraction * last).round().clamp(0.0, last) as usize];
    }
    fn blocks(&self, world: &World) -> Vec<ContentRef> {
        use crate::world::{blocks::distribution::runtime::LogisticsBlock, meta::BuildVisibility};
        let search = self.search.trim().split(' ').filter(|word| !word.is_empty())
            .collect::<Vec<_>>().join(" ").to_lowercase();
        let mut blocks: Vec<_> = world
            .blocks
            .iter()
            .filter(|block| {
                block.in_editor
                    && !matches!(block.build_visibility, BuildVisibility::DebugOnly)
                    && block
                        .content
                        .ui_icon
                        .as_ref()
                        .is_some_and(|icon| icon.name != "error")
                    && (search.is_empty()
                        || block
                            .content
                            .localized_name
                            .to_lowercase()
                            .contains(&search))
            })
            .collect();
        blocks.sort_by_cached_key(|block| {
            let core = world.logistics.definitions.get(&block.object_id())
                .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)));
            (!core, block.synthetic(), block.is_overlay(), block.id())
        });
        blocks.into_iter().map(|block| block.reference()).collect()
    }
    fn tool_cell(&self, column: i32, row: i32) -> Bounds {
        // The spanning separator adds one pixel per column to the 58px cells.
        let s = self.scale;
        let top = (row * 58 + if row >= 4 { 4 } else { 0 }) as f32;
        let size = (58.0 * s).round();
        Bounds::new(((column as f32 * 59.0 + 0.5) * s).round(),
            self.height - (top * s).round() - size, size, size)
    }
    fn tool_bounds(&self, tool: EditorTool) -> Bounds {
        if self.desktop_view.is_some() {
            let (column, row) = match tool {
                EditorTool::Zoom => (2, 0),
                EditorTool::Pick => (2, 1),
                EditorTool::Line => (0, 2),
                EditorTool::Pencil => (1, 2),
                EditorTool::Eraser => (2, 2),
                EditorTool::Fill => (0, 3),
                EditorTool::Spray => (1, 3),
            };
            return self.tool_cell(column, row);
        }
        let index = tool as usize;
        let s = self.scale;
        Bounds::new(
            (index % 2) as f32 * 60.0 * s,
            self.height - (index / 2 + 1) as f32 * 60.0 * s,
            58.0 * s,
            58.0 * s,
        )
    }
    fn mode_bounds(&self, tool: EditorTool, index: usize) -> Bounds {
        let anchor = self.tool_bounds(tool);
        // The original table's top-left is the tool button's bottom-left.
        // It follows the button, without an added screen-edge clamp.
        Bounds::new(anchor.x, anchor.y - (index + 1) as f32 * 70.0 * self.scale,
            300.0 * self.scale, 70.0 * self.scale)
    }
    fn controls(&self, world: &World) -> Vec<(Hit, Bounds, String)> {
        let s = self.scale;
        let mut out = Vec::new();
        if self.menu_shown {
            // MapEditorDialog's menu rows; metadata and its seven child routes
            // belong to MapInfoDialog, not inline fields or duplicate buttons.
            for (slot, hit, label) in [
                (0, Hit::Save, "@editor.savemap"),
                (1, Hit::Info, "@editor.mapinfo"),
                (2, Hit::Generate, "@editor.generate"),
                (3, Hit::Resize, "@editor.resize"),
                (4, Hit::Import, "@editor.import"),
                (5, Hit::Export, "@editor.export"),
                (6, Hit::EditInGame, "@editor.ingame"),
                (7, Hit::Playtest, "@editor.playtest"),
            ] {
                out.push((hit, Bounds::new(
                    self.width / 2.0 - 185.0 * s + (slot % 2) as f32 * 190.0 * s,
                    self.height / 2.0 + 160.0 * s - (slot / 2) as f32 * 65.0 * s,
                    180.0 * s, 60.0 * s,
                ), label.into()));
            }
            out.push((Hit::SectorGenerate, Bounds::new(self.width/2.0-185.0*s,
                self.height/2.0-100.0*s,370.0*s,60.0*s), "@editor.sectorgenerate".into()));
            out.push((Hit::Exit, Bounds::new(self.width/2.0-185.0*s,
                self.height/2.0-165.0*s,370.0*s,60.0*s), "@quit".into()));
            out.push((Hit::Back, Bounds::new(self.width/2.0-105.0*s,
                self.height/2.0-235.0*s,210.0*s,64.0*s), "@back".into()));
            return out;
        }
        for tool in EditorTool::ALL {
            out.push((
                Hit::Tool(tool),
                self.tool_bounds(tool),
                format!("@tool.{}.name", tool.name()),
            ));
        }
        out.push((Hit::Brush, self.brush_bounds(), "@editor.brush".into()));
        if let Some(view) = self.desktop_view {
            for (hit, column, row, label) in [
                (Hit::Menu, 0, 0, "@menu"),
                (Hit::Grid, 1, 0, "@editor.grid"),
                (Hit::Undo, 0, 1, "@editor.undo"),
                (Hit::Redo, 1, 1, "@editor.redo"),
                (Hit::Rotate, 2, 3, "@editor.rotate"),
            ] {
                out.push((hit, self.tool_cell(column, row), label.into()));
            }
            let brush = self.brush_bounds();
            for (row, (hit, label)) in [
                (Hit::Buildings, "@editor.showblocks"),
                (Hit::Terrain, "@editor.showterrain"),
                (Hit::Floor, "@editor.showfloor"),
            ].into_iter().enumerate() {
                let y = brush.y - (38.0 + 36.0 * row as f32) * s;
                out.push((hit, Bounds::new(2.0 * s, y, view.x - 4.0 * s, 32.0 * s), label.into()));
            }
            out.push((Hit::Center, Bounds::new(0.0, brush.y - 162.0 * s, view.x, 50.0 * s),
                "@editor.center".into()));
        } else {
            for (index, (hit, label)) in [
                (Hit::Menu, "@menu"),
                (Hit::Undo, "@editor.undo"),
                (Hit::Redo, "@editor.redo"),
                (Hit::Grid, "@editor.grid"),
                (Hit::Floor, "@editor.showfloor"),
                (Hit::Terrain, "@editor.showterrain"),
                (Hit::Buildings, "@editor.showblocks"),
                (Hit::Rotate, "@editor.rotate"),
            ].into_iter().enumerate() {
                out.push((hit, Bounds::new(index as f32 * 105.0 * s,
                    8.0 * s, 101.0 * s, 58.0 * s), label.into()));
            }
        }
        for team in 0..6 {
            let bounds = if self.desktop_view.is_some() {
                self.tool_cell(team as i32 % 3, 4 + team as i32 / 3)
            } else {
                Bounds::new(
                    self.width - 302.0 * s + team as f32 * 50.0 * s,
                    74.0 * s,
                    48.0 * s,
                    48.0 * s,
                )
            };
            out.push((Hit::Team(team), bounds, String::new()));
        }
        let pane = self.palette_bounds(world);
        out.push((
            Hit::Search,
            Bounds::new(
                pane.x,
                self.height - 54.0 * s,
                pane.width,
                52.0 * s,
            ),
            self.search.clone(),
        ));
        let top = pane.y + pane.height;
        let blocks = self.blocks(world);
        let scroll = self.block_scroll.min(self.palette_scroll_limit(blocks.len(), pane));
        for (index, block) in blocks.into_iter().enumerate() {
            let bounds = Bounds::new(
                pane.x + (index % 6) as f32 * 50.0 * s,
                top - (index / 6 + 1) as f32 * 50.0 * s + scroll,
                50.0 * s,
                50.0 * s,
            );
            // Arc culls whole cells outside the viewport and clips partial rows.
            if pane.height > 0.0 && bounds.y < top && bounds.y + bounds.height > pane.y {
                out.push((Hit::Block(block), bounds, String::new()));
            }
        }
        if self.color_config(world) {
            // ColoredFloor.showColorEdit belongs in the configuration row,
            // clear of the Zoom cell in the desktop tool table.
            let bounds = if self.desktop_view.is_some() {
                Bounds::new(pane.x + 3.0 * s, top + 3.0 * s, 250.0 * s, 58.0 * s)
            } else {
                Bounds::new(122.0 * s, self.height - 52.0 * s, 50.0 * s, 50.0 * s)
            };
            out.push((Hit::Color, bounds, "@color".into()));
        }
        out
    }
    fn hit(&self, world: &World) -> Option<Hit> {
        if !self.menu_shown {
            if let Some(tool) = self.tool_popup {
                for index in 0..tool.modes().len() {
                    if self.mode_bounds(tool, index).contains(self.pointer[0], self.pointer[1]) {
                        return Some(Hit::Mode(index as i32));
                    }
                }
            }
        }
        self.controls(world)
            .into_iter()
            .find(|(hit, bounds, _)| self.control_contains(hit, *bounds, world))
            .map(|(hit, _, _)| hit)
    }
    fn exit_button(&self, index: usize) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 202.0 * self.scale + index as f32 * 204.0 * self.scale,
            self.height / 2.0 - 86.0 * self.scale,
            200.0 * self.scale,
            54.0 * self.scale,
        )
    }
    fn exit_hit(&self) -> Option<Hit> {
        [Hit::CancelExit, Hit::ConfirmExit]
            .into_iter()
            .enumerate()
            .find(|(index, _)| self.exit_button(*index).contains(self.pointer[0], self.pointer[1]))
            .map(|(_, hit)| hit)
    }
    fn finish_exit_confirmation(&mut self, confirmed: bool) -> Vec<EditorCommand> {
        self.exit_confirmation = false;
        self.pressed = None;
        if confirmed { vec![EditorCommand::Exit] } else { Vec::new() }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Vec<EditorCommand>> {
        if self.exit_confirmation {
            match event {
                UiInput::PointerMoved { x, y } => self.pointer = [x, y],
                UiInput::KeyEscape => return Ok(self.finish_exit_confirmation(false)),
                UiInput::KeyEnter => return Ok(self.finish_exit_confirmation(true)),
                UiInput::PointerDown => self.pressed = self.exit_hit(),
                UiInput::PointerUp => {
                    let pressed = self.pressed.take();
                    if pressed == self.exit_hit() {
                        match pressed {
                            Some(Hit::CancelExit) => return Ok(self.finish_exit_confirmation(false)),
                            Some(Hit::ConfirmExit) => return Ok(self.finish_exit_confirmation(true)),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            return Ok(Vec::new());
        }
        if self.color_picker.shown {
            if let Some(color) = self.color_picker.input(event) {
                let block = self.color_block.take().unwrap();
                world.resolve_block_mut(&block).last_config =
                    Some(Rc::new(Object::Integer(color.rgba() as i32)));
            }
            return Ok(Vec::new());
        }
        if self.generate.shown {
            if let UiInput::PointerMoved { x, y } = &event {
                self.pointer = [*x, *y];
            }
            let mut commands = Vec::new();
            for command in self.generate.input(event, world, frame.services.registry) {
                match command {
                    GenerateCommand::Apply => {
                        self.editor.apply_filters(
                            world,
                            &mut self.generate.filters,
                            combat,
                            access,
                            frame,
                        )?;
                        self.generate.finish_apply();
                        self.saved = false;
                    }
                    GenerateCommand::Copy => commands.push(EditorCommand::CopyFilters),
                    GenerateCommand::Paste => commands.push(EditorCommand::PasteFilters),
                    GenerateCommand::Store => unreachable!(),
                    GenerateCommand::Reset => unreachable!("The applied generator has no reset menu item"),
                }
            }
            return Ok(commands);
        }
        let mut commands = Vec::new();
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                let view = self.view_bounds();
                let over_view = !self.menu_shown && view.contains(x, y) && self.hit(world).is_none();
                // GestureDetector sees the whole scene before the touch-focus
                // listener. Scene hover updates must not replace its last sample.
                if let Some(previous) = self.drag_pointer {
                    self.drag_pointer = Some([x, y]);
                    if self.tap_center.is_some_and(|[cx, cy]| {
                        (x - cx).abs() >= 20.0 || (y - cy).abs() >= 20.0
                    }) {
                        self.tap_center = None;
                    }
                    if self.tool == EditorTool::Zoom && self.tap_center.is_none() && over_view {
                        self.offset[0] += (x - previous[0]) / self.zoom;
                        self.offset[1] += (y - previous[1]) / self.zoom;
                    }
                }
                if self.pressed == Some(Hit::Brush) {
                    self.drag_brush();
                    if self.canvas_buttons.is_empty() {
                        return Ok(commands);
                    }
                }
                if !self.menu_shown {
                    self.update_scroll_focus(world);
                }
                // Arc sends drags to the element that took touch focus on press.
                let mouse_moved = over_view && self.drag_pointer.is_none()
                    && self.pressed.is_none() && self.right_tool_press.is_none();
                if !self.menu_shown && (!self.canvas_buttons.is_empty() || mouse_moved) {
                    self.view_mouse = [x - view.x, y - view.y];
                }
                // A captured right-button stroke keeps erasing beyond the
                // scissor. Only Zoom.pan depends on the current hover element.
                if self.drawing && !self.menu_shown && view.width > 0.0 && view.height > 0.0 {
                    let next = self.project(world);
                    if self.tool.draggable() && next != self.last {
                        self.saved = false;
                        for (x, y) in line_tiles(self.last, next) {
                            self.tool.touched(
                                &mut self.editor,
                                world,
                                x,
                                y,
                                &self.tool_modes,
                                combat,
                                access,
                                frame,
                            )?;
                        }
                    }
                    self.last = if self.tool == EditorTool::Line && self.mode() == 1 {
                        if (next.0 - self.start.0).abs() > (next.1 - self.start.1).abs() {
                            (next.0, self.start.1)
                        } else {
                            (self.start.0, next.1)
                        }
                    } else {
                        next
                    };
                }
            }
            UiInput::Scroll { amount } => {
                if !self.menu_shown && !self.view_scroll_focus {
                    let limit = self.palette_scroll_limit(self.blocks(world).len(), self.palette_bounds(world));
                    self.block_scroll = (self.block_scroll.min(limit) + amount * 40.0 * self.scale)
                        .clamp(0.0, limit);
                }
            }
            UiInput::KeyEscape => {
                if self.menu_shown {
                    self.menu_shown = false;
                    self.focused = None;
                }
            }
            UiInput::Text(text) => match self.focused.as_ref() {
                Some(Hit::Search) => {
                    self.search.push_str(&text);
                    self.block_scroll = 0.0;
                }
                _ => {}
            },
            UiInput::KeyBackspace => match self.focused.as_ref() {
                Some(Hit::Search) => {
                    self.search.pop();
                    self.block_scroll = 0.0;
                }
                _ => {}
            },
            UiInput::KeyEnter => self.focused = None,
            event @ (UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown) => {
                let button = match event {
                    UiInput::PointerRightDown => Key::MouseRight,
                    UiInput::PointerMiddleDown => Key::MouseMiddle,
                    _ => Key::MouseLeft,
                };
                let hit = self.hit(world);
                let view = self.view_bounds();
                let on_canvas = hit.is_none() && !self.menu_shown
                    && view.contains(self.pointer[0], self.pointer[1]);
                if !self.menu_shown && (self.desktop_view.is_some() || on_canvas) {
                    self.drag_pointer = Some(self.pointer);
                    self.tap_center = Some(self.pointer);
                }
                if button == Key::MouseLeft {
                    self.pressed = hit.clone();
                    if self.pressed == Some(Hit::Brush) {
                        self.drag_brush();
                    }
                    self.focused = hit.as_ref().filter(|hit| matches!(hit, Hit::Search)).cloned();
                } else if button == Key::MouseRight && !self.menu_shown {
                    if let Some(Hit::Tool(tool)) = &hit {
                        if !tool.modes().is_empty() {
                            self.right_tool_press = Some(*tool);
                            return Ok(commands);
                        }
                    }
                }
                if on_canvas {
                    self.canvas_buttons.insert(button);
                    if button != Key::MouseLeft {
                        self.last_tool = Some(self.tool);
                        self.set_tool(if button == Key::MouseRight {
                            EditorTool::Eraser
                        } else {
                            EditorTool::Zoom
                        });
                    }
                    self.drawing = true;
                    self.view_mouse = [self.pointer[0] - view.x, self.pointer[1] - view.y];
                    self.start = self.project(world);
                    self.last = self.start;
                    self.tool.touched(
                        &mut self.editor,
                        world,
                        self.start.0,
                        self.start.1,
                        &self.tool_modes,
                        combat,
                        access,
                        frame,
                    )?;
                    if self.tool == EditorTool::Pick {
                        self.character_field = None;
                    }
                    if self.tool.edits() {
                        self.saved = false;
                    }
                }
            }
            event @ (UiInput::PointerUp | UiInput::PointerRightUp | UiInput::PointerMiddleUp) => {
                self.drag_pointer = None;
                self.tap_center = None;
                if matches!(event, UiInput::PointerRightUp) {
                    if let Some(tool) = self.right_tool_press.take() {
                        if self.hit(world) == Some(Hit::Tool(tool)) {
                            self.tool_popup = Some(tool);
                        }
                        return Ok(commands);
                    }
                }
                // Scene.touchUp dispatches to the view only for the button that took touch focus.
                let button = match event {
                    UiInput::PointerRightUp => Key::MouseRight,
                    UiInput::PointerMiddleUp => Key::MouseMiddle,
                    _ => Key::MouseLeft,
                };
                if self.canvas_buttons.remove(&button) {
                    self.drawing = false;
                    let view = self.view_bounds();
                    if self.tool == EditorTool::Line && view.width > 0.0 && view.height > 0.0 {
                        let end = self.project(world);
                        self.saved = false;
                        self.tool.touched_line(
                            &mut self.editor,
                            world,
                            self.start,
                            end,
                            self.tool_modes[self.tool as usize],
                            combat,
                            access,
                            frame,
                        )?;
                    }
                    self.editor.flush_op();
                    if button != Key::MouseLeft {
                        if let Some(tool) = self.last_tool.take() {
                            self.set_tool(tool);
                        }
                    }
                    return Ok(commands);
                }
                if button != Key::MouseLeft {
                    return Ok(commands);
                }
                let pressed = self.pressed.take();
                if pressed == Some(Hit::Brush) {
                    self.drag_brush();
                    return Ok(commands);
                }
                if pressed != self.hit(world) {
                    return Ok(commands);
                }
                match pressed {
                    Some(Hit::Menu) => self.menu_shown = true,
                    Some(Hit::Back) => self.menu_shown = false,
                    Some(Hit::Save) => commands.push(EditorCommand::Save),
                    Some(Hit::Info) => commands.push(EditorCommand::Info),
                    Some(Hit::Resize) => commands.push(EditorCommand::Resize),
                    Some(Hit::SectorGenerate) => commands.push(EditorCommand::SectorGenerate),
                    Some(Hit::Generate) => {
                        self.generate.show(world, self.pointer);
                        self.menu_shown = false;
                    }
                    Some(Hit::Import) => commands.push(EditorCommand::Import),
                    Some(Hit::Export) => commands.push(EditorCommand::Export),
                    Some(Hit::EditInGame) => {
                        self.menu_shown = false;
                        commands.push(EditorCommand::EditInGame);
                    }
                    Some(Hit::Playtest) => commands.push(EditorCommand::Playtest),
                    Some(Hit::Exit) => {
                        // Source tryExit always confirms, then the menu hides.
                        self.exit_confirmation = true;
                        self.menu_shown = false;
                        self.focused = None;
                    }
                    Some(Hit::Undo) if self.editor.can_undo() => {
                        self.editor.undo(world, combat, access, frame)?;
                        self.saved = false;
                    }
                    Some(Hit::Redo) if self.editor.can_redo() => {
                        self.editor.redo(world, combat, access, frame)?;
                        self.saved = false;
                    }
                    Some(Hit::Tool(tool)) => {
                        self.set_tool(tool);
                        self.tool_popup = None;
                    }
                    Some(Hit::Mode(mode)) => {
                        let tool = self.tool_popup.take().unwrap();
                        let selected = &mut self.tool_modes[tool as usize];
                        *selected = if *selected == mode { -1 } else { mode };
                    }
                    Some(Hit::Team(team)) => self.editor.draw_team = team,
                    Some(Hit::Block(block)) => self.editor.draw_block = block,
                    Some(Hit::Grid) => self.grid = !self.grid,
                    Some(Hit::Floor) => self.editor.show_floor = !self.editor.show_floor,
                    Some(Hit::Terrain) => self.editor.show_terrain = !self.editor.show_terrain,
                    Some(Hit::Buildings) => {
                        self.editor.show_buildings = !self.editor.show_buildings
                    }
                    Some(Hit::Rotate) => self.editor.rotation = (self.editor.rotation + 1) % 4,
                    Some(Hit::Center) => self.center(),
                    Some(Hit::Color) => {
                        let block = self.editor.draw_block.clone();
                        let Some(Object::Integer(color)) =
                            world.resolve_block(&block).last_config.as_deref()
                        else {
                            unreachable!()
                        };
                        self.color_block = Some(block);
                        self.color_picker.show(rgba(*color as u32), false);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(commands)
    }
    fn unproject_view_point(&self, world: &World, x: i32, y: i32) -> Vec2 {
        let view = self.view_bounds();
        let (width, height) = self.map_size(view, world);
        Vec2::new(
            x as f32 / world.width() as f32 * width + self.offset[0] * self.zoom
                - width / 2.0 + view.width / 2.0 + view.x,
            y as f32 / world.height() as f32 * height + self.offset[1] * self.zoom
                - height / 2.0 + view.height / 2.0 + view.y,
        )
    }

    /// Arc Lines.rect draws its stroke inward with four Fill.crect calls.
    fn view_rect(list: &mut DrawList, x: f32, y: f32, width: f32, height: f32) {
        let stroke = list.stroke;
        list.rect(x, y, width, stroke);
        list.rect(x, y + height, width, -stroke);
        list.rect(x + width, y, -stroke, height);
        list.rect(x, y, stroke, height);
    }

    fn brush_polygon(&self, list: &mut DrawList, index: usize, origin: Vec2, scale: f32) {
        let polygon = &self.brush_polygons[index];
        for (index, point) in polygon.iter().enumerate() {
            let next = &polygon[if index == polygon.len() - 1 { 0 } else { index + 1 }];
            crate::entities::effect::lines::line(
                list,
                point.x * scale + origin.x, point.y * scale + origin.y,
                next.x * scale + origin.x, next.y * scale + origin.y,
                true,
            );
        }
    }

    /// Called after the map body and before popping the same MapView scissor.
    fn draw_view_overlays(&self, list: &mut DrawList, world: &World, mobile: bool) {
        use crate::{entities::effect::lines, graphics::Pal};
        let bounds = self.map_bounds(world);
        let view = self.view_bounds();
        let cx = view.x + view.width / 2.0 + self.offset[0] * self.zoom;
        let cy = view.y + view.height / 2.0 + self.offset[1] * self.zoom;
        let left = cx - bounds.width / 2.0;
        let right = cx + bounds.width / 2.0;
        let bottom = cy - bounds.height / 2.0;
        let top = cy + bounds.height / 2.0;
        if self.grid {
            list.color = Color::GRAY;
            GridImage::new(world.width(), world.height()).draw(list, bounds);
            list.stroke = 2.0;
            list.color = Pal::BULLET_YELLOW_BACK;
            lines::line(list, left, cy - bounds.height / 4.0,
                right, cy - bounds.height / 4.0, true);
            lines::line(list, cx - bounds.width / 4.0, bottom,
                cx - bounds.width / 4.0, top, true);
            lines::line(list, left, cy + bounds.height / 4.0,
                right, cy + bounds.height / 4.0, true);
            lines::line(list, cx + bounds.width / 4.0, bottom,
                cx + bounds.width / 4.0, top, true);
            list.stroke = 3.0;
            list.color = Pal::ACCENT;
            lines::line(list, left, cy, right, cy, true);
            lines::line(list, cx, bottom, cx, top, true);
            list.reset();
        }

        // The source starts at brush index zero when no preset matches.
        let index = MapEditor::BRUSH_SIZES.iter()
            .position(|size| self.editor.brush_size == *size).unwrap_or(0);
        let scaling = bounds.width / world.width() as f32;
        list.color = Pal::ACCENT;
        list.stroke = 2.0 * self.scale;
        let block = world.resolve_block(&self.editor.draw_block);
        if (!block.is_multiblock() || self.tool == EditorTool::Eraser)
            && self.tool != EditorTool::Fill
        {
            if self.tool == EditorTool::Line && self.drawing {
                let first = self.unproject_view_point(world, self.start.0, self.start.1);
                let last = self.unproject_view_point(world, self.last.0, self.last.1);
                self.brush_polygon(list, index, first, scaling);
                self.brush_polygon(list, index, last, scaling);
            }
            if (self.tool.edits() || (self.tool == EditorTool::Line && !self.drawing))
                && (!mobile || self.drawing)
            {
                let (x, y) = self.project_view_point(world, self.view_mouse[0], self.view_mouse[1]);
                let point = self.unproject_view_point(world, x, y);
                if self.tool == EditorTool::Pencil && self.mode() == 1 {
                    let radius = scaling * (if self.editor.brush_size == 1.5 {
                        1.0
                    } else {
                        self.editor.brush_size
                    } + 0.5);
                    Self::view_rect(list,
                        point.x + scaling / 2.0 - radius,
                        point.y + scaling / 2.0 - radius,
                        radius * 2.0, radius * 2.0,
                    );
                } else {
                    self.brush_polygon(list, index, point, scaling);
                }
            }
        } else if (self.tool.edits() || self.tool == EditorTool::Line) && (!mobile || self.drawing) {
            let (x, y) = self.project_view_point(world, self.view_mouse[0], self.view_mouse[1]);
            let point = self.unproject_view_point(world, x, y);
            let offset = if block.size % 2 == 0 { scaling / 2.0 } else { 0.0 };
            let radius = scaling * block.size as f32 / 2.0;
            Self::view_rect(list,
                point.x + scaling / 2.0 + offset - radius,
                point.y + scaling / 2.0 + offset - radius,
                radius * 2.0, radius * 2.0,
            );
        }
        list.color = Pal::ACCENT;
        list.stroke = 3.0 * self.scale;
        Self::view_rect(list, view.x, view.y, view.width, view.height);
        list.reset();
    }

    // Source UI.showConfirm uses a non-fill-parent dialog, a wrapped label,
    // and 200x54 Cancel/OK buttons; Enter accepts and Escape cancels.
    fn draw_exit_confirmation(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, mobile: bool) {
        let s = self.scale;
        let text_width = if mobile { 400.0 } else { 500.0 };
        let width = (text_width + 28.0) * s;
        let panel = Bounds::new(self.width / 2.0 - width / 2.0, self.height / 2.0 - 102.0 * s, width, 240.0 * s);
        styles.get("defaultDialog").drawable("stageBackground").unwrap()
            .draw(list, Bounds::new(0.0, 0.0, self.width, self.height), s, 1.0);
        styles.get("defaultDialog").drawable("background").unwrap().draw(list, panel, s, 1.0);
        list.color = crate::graphics::Pal::ACCENT;
        list.text(bundle.resolve("@confirm"), [self.width / 2.0, panel.y + panel.height - 28.0 * s],
            s, 0.0, align::CENTER, FontKind::Default);
        list.color = WHITE;
        list.text_wrapped(bundle.resolve("@editor.unsaved"), [self.width / 2.0, self.height / 2.0 + 58.0 * s],
            text_width * s, s, align::TOP | align::CENTER, FontKind::Default);
        for (index, (hit, label, icon)) in [
            (Hit::CancelExit, "@cancel", "cancel"),
            (Hit::ConfirmExit, "@ok", "ok"),
        ].into_iter().enumerate() {
            let bounds = self.exit_button(index);
            let state = if self.pressed.as_ref() == Some(&hit) { "down" }
                else if bounds.contains(self.pointer[0], self.pointer[1]) { "over" } else { "up" };
            styles.get("defaultt").drawable(state).unwrap().draw(list, bounds, s, 1.0);
            list.color = WHITE;
            crate::ui::icon_draw::centered_font(list, icon_code(icon).unwrap(), crate::ui::fonts::icon_font(icon),
                [bounds.x + 28.0 * s, bounds.y + bounds.height / 2.0]);
            list.text(bundle.resolve(label), [bounds.x + bounds.width / 2.0 + 16.0 * s, bounds.y + bounds.height / 2.0],
                s, 0.0, align::CENTER, FontKind::Default);
        }
        list.reset();
    }
    fn draw_tool_popup(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let Some(tool) = self.tool_popup else { return; };
        let anchor = self.tool_bounds(tool);
        let height = tool.modes().len() as f32 * 70.0 * self.scale;
        styles.drawables["black9"].draw(list,
            Bounds::new(anchor.x, anchor.y - height, 300.0 * self.scale, height), self.scale, 1.0);
        for (index, mode) in tool.modes().iter().enumerate() {
            let bounds = self.mode_bounds(tool, index);
            let hit = Hit::Mode(index as i32);
            let state = if self.pressed.as_ref() == Some(&hit) { "down" }
                else if self.tool_modes[tool as usize] == index as i32 { "checked" }
                else if bounds.contains(self.pointer[0], self.pointer[1]) { "over" }
                else { "up" };
            styles.get("flatTogglet").drawable(state).unwrap().draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            // Both original labels use the default font, left aligned in a
            // two-row button. The description retains its light-gray tint.
            list.text(format!("{}\n[lightgray]{}",
                bundle.get(&format!("toolmode.{mode}")).unwrap(),
                bundle.get(&format!("toolmode.{mode}.description")).unwrap()),
                [bounds.x + 6.0 * self.scale, bounds.y + bounds.height / 2.0],
                self.scale, 0.0, align::LEFT, FontKind::Default);
        }
        list.reset();
    }
    /// One native frame consumes the editor's existing dirty tile queues before
    /// submitting the retained map caches. The game renderer owns separate caches.
    pub fn prepare_renderer(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        rules: &Rules,
        regions: &impl crate::graphics::draw::RegionSource,
        frame_id: u64,
    ) -> std::io::Result<Vec<crate::graphics::block_shadow::BlockMaskUpdate>> {
        let prepared = self.renderer.prepare(
            world, units, rules, regions, &mut self.editor.invalidations,
            self.editor.show_floor, self.editor.show_terrain, self.editor.show_buildings,
            frame_id,
        )?;
        self.rendered_map = Rc::new(prepared.draw);
        Ok(prepared.masks)
    }
    pub fn rendered_map(&self) -> &crate::editor::editor_renderer::EditorDraw {
        &self.rendered_map
    }
    pub fn draw(&self, list: &mut DrawList, world: &World, bundle: &Bundle, styles: &Styles, mobile: bool) {
        list.color = rgba(0x000000ff);
        list.rect(0.0, 0.0, self.width, self.height);
        let view = self.view_bounds();
        if world.width() != 0 && world.height() != 0 && view.width >= 1.0 && view.height >= 1.0 {
            let bounds = self.map_bounds(world);
            list.push_clip(view.rect());
            list.color = crate::graphics::Pal::REMOVE;
            list.stroke = 2.0;
            Self::view_rect(list, bounds.x - 1.0, bounds.y - 1.0,
                bounds.width + 2.0, bounds.height + 2.0);
            list.reset();
            // EditorRenderer.draw maps world tile centers through +tilesize/2
            // into the original MapView rectangle. GPU caches preserve their
            // local coordinates across zoom, pan and window resizes.
            let mut transform = crate::arc::math::Mat::new();
            transform.set_to_translation(bounds.x, bounds.y)
                .scale(
                    bounds.width / (world.width() as f32 * crate::world::TILE_SIZE),
                    bounds.height / (world.height() as f32 * crate::world::TILE_SIZE),
                )
                .translate(crate::world::TILE_SIZE / 2.0, crate::world::TILE_SIZE / 2.0);
            list.push(crate::graphics::draw::Primitive::EditorMap {
                draw: self.rendered_map.clone(), transform,
            });
            list.reset();
            self.draw_view_overlays(list, world, mobile);
            list.pop_clip();
        }
        if let Some(view) = self.desktop_view {
            list.color = crate::graphics::Pal::GRAY;
            list.rect(0.0, self.height - (236.0 * self.scale).round(), view.x, (4.0 * self.scale).round());
            list.reset();
        }
        if self.menu_shown {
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
        }
        let pane = self.palette_bounds(world);
        for (hit, bounds, label) in self.controls(world) {
            if hit == Hit::Brush {
                let s = self.scale;
                let slider = styles.get("defaultSlider");
                let index = MapEditor::BRUSH_SIZES.iter()
                    .position(|&size| size == self.editor.brush_size).unwrap();
                let fraction = index as f32 / (MapEditor::BRUSH_SIZES.len() - 1) as f32;
                let y = bounds.y + bounds.height / 2.0;
                let track = Bounds::new(bounds.x, (y - 13.5 * s).round(), bounds.width, (27.0 * s).round());
                let knob = Bounds::new(
                    (bounds.x + 4.0 * s + fraction * (bounds.width - 37.0 * s)).round(),
                    bounds.y.round(), (29.0 * s).round(), (42.0 * s).round(),
                );
                let state = if self.pressed == Some(Hit::Brush) { "knobDown" }
                    else if bounds.contains(self.pointer[0], self.pointer[1]) { "knobOver" }
                    else { "knob" };
                list.color = WHITE;
                slider.drawable("background").unwrap().draw(list, track, s, 1.0);
                slider.drawable(state).unwrap().draw(list, knob, s, 1.0);
                list.text(bundle.resolve(&label), [bounds.x + bounds.width / 2.0, y],
                    s, 0.0, align::CENTER, FontKind::Outline);
                continue;
            }
            if hit == Hit::Center {
                let state = if self.pressed == Some(Hit::Center) { "down" }
                    else if bounds.contains(self.pointer[0], self.pointer[1]) { "over" } else { "up" };
                styles.get("flatt").drawable(state).unwrap().draw(list, bounds, self.scale, 1.0);
                let y = bounds.y + bounds.height / 2.0;
                list.color = WHITE;
                crate::ui::icon_draw::centered(list, icon_code("move").unwrap(),
                    [bounds.x + 21.0 * self.scale, y]);
                list.push_clip(bounds.rect());
                list.text(bundle.resolve(&label), [bounds.x + 40.0 * self.scale, y],
                    self.scale * 0.85, 0.0, align::LEFT, FontKind::Default);
                list.pop_clip();
                continue;
            }
            let checked = match &hit {
                Hit::Tool(tool) => self.tool == *tool,
                Hit::Team(team) => self.editor.draw_team == *team,
                Hit::Block(block) => &self.editor.draw_block == block,
                Hit::Grid => self.grid,
                Hit::Floor => self.editor.show_floor,
                Hit::Terrain => self.editor.show_terrain,
                Hit::Buildings => self.editor.show_buildings,
                _ => false,
            };
            let over = self.control_contains(&hit, bounds, world);
            let partial_row = bounds.y < pane.y || bounds.y + bounds.height > pane.y + pane.height;
            if matches!(&hit, Hit::Block(_)) {
                if partial_row {
                    list.push_clip(pane.rect());
                }
                let state = if over && self.pressed.as_ref() == Some(&hit) {
                    "down"
                } else if checked {
                    "checked"
                } else if over {
                    "over"
                } else {
                    "up"
                };
                styles.get("clearNoneTogglei").drawable(state).unwrap()
                    .draw(list, bounds, self.scale, 1.0);
            } else {
                button(list, styles, bounds, self.scale, self.pressed.as_ref() == Some(&hit), checked, over);
            }
            list.color = WHITE;
            match hit {
                Hit::Block(block) => {
                    if let Some(icon) = &world.resolve_block(&block).content.ui_icon {
                        let size = 32.0 * self.scale;
                        let [x, y, width, height] = crate::graphics::draw::glyph_drawable_rect(
                            [
                                bounds.x + (bounds.width - size) / 2.0,
                                bounds.y + (bounds.height - size) / 2.0,
                                size,
                                size,
                            ],
                            [icon.width, icon.height],
                            true,
                        );
                        list.sprite(
                            &icon.name,
                            x + width / 2.0,
                            y + height / 2.0,
                            width,
                            height,
                            0.0,
                        );
                    }
                    if partial_row {
                        list.pop_clip();
                    }
                }
                Hit::Team(team) => {
                    list.color = crate::game::Team::get(team as i32).color;
                    list.rect(
                        bounds.x + 12.0 * self.scale,
                        bounds.y + 12.0 * self.scale,
                        bounds.width - 24.0 * self.scale,
                        bounds.height - 24.0 * self.scale,
                    );
                }
                Hit::Menu if self.desktop_view.is_some() => {
                    crate::ui::icon_draw::centered(list, icon_code("menu").unwrap(),
                        [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0]);
                }
                Hit::Undo | Hit::Redo | Hit::Grid | Hit::Rotate => {
                    let icon = match hit {
                        Hit::Undo => "undo",
                        Hit::Redo => "redo",
                        Hit::Grid => "grid",
                        Hit::Rotate => "right",
                        _ => unreachable!(),
                    };
                    if (hit == Hit::Undo && !self.editor.can_undo())
                        || (hit == Hit::Redo && !self.editor.can_redo())
                    {
                        list.color = rgba(0x777777ff);
                    }
                    crate::ui::icon_draw::centered(
                        list,
                        icon_code(icon).unwrap(),
                        [
                            bounds.x + bounds.width / 2.0,
                            bounds.y + bounds.height / 2.0,
                        ],
                    );
                }
                Hit::Tool(tool) => {
                    if let Some(icon) = icon_code(tool.name()) {
                        crate::ui::icon_draw::centered(
                            list,
                            icon,
                            [
                                bounds.x + bounds.width / 2.0,
                                bounds.y + bounds.height / 2.0,
                            ],
                        );
                    }
                    let mode = self.tool_modes[tool as usize];
                    if mode != -1 {
                        list.color = crate::graphics::Pal::REMOVE;
                        list.text(format!("M{} ", mode + 1),
                            [bounds.x + bounds.width, bounds.y], self.scale, 0.0,
                            align::BOTTOM | align::RIGHT, FontKind::Default);
                    }
                }
                _ => {
                    if (hit == Hit::Undo && !self.editor.can_undo())
                        || (hit == Hit::Redo && !self.editor.can_redo())
                    {
                        list.color = rgba(0x777777ff);
                    }
                    list.text(
                        if matches!(hit, Hit::Search) {
                            label.as_str()
                        } else {
                            bundle.resolve(&label)
                        },
                        [
                            bounds.x + bounds.width / 2.0,
                            bounds.y + bounds.height / 2.0,
                        ],
                        self.scale * 0.85,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            }
        }
        if self.menu_shown {
            list.color = WHITE;
            list.text(
                bundle.resolve("@editor.name"),
                [self.width / 2.0, self.height / 2.0 + 230.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        if !self.menu_shown {
            let s = self.scale;
            let selected = world.resolve_block(&self.editor.draw_block);
            list.color = WHITE;
            list.push_clip(Bounds::new(pane.x, self.height - 100.0 * s,
                pane.width, 46.0 * s).rect());
            list.text_wrapped(&selected.content.localized_name,
                [pane.x + pane.width / 2.0, self.height - 77.0 * s],
                200.0 * s, s, align::CENTER, FontKind::Default);
            list.pop_clip();
            self.draw_tool_popup(list, bundle, styles);
        }
        list.reset();
        if self.generate.shown {
            self.generate.draw(list, world, bundle, styles);
        }
        if self.color_picker.shown {
            self.color_picker.draw(list, bundle, styles);
        }
        if self.exit_confirmation {
            self.draw_exit_confirmation(list, bundle, styles, mobile);
        }
    }
}
