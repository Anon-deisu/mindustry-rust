// Source: core/src/mindustry/editor/MapEditorDialog.java
// Source: core/src/mindustry/editor/MapView.java
pub(crate) mod block_selection;
mod map_view;
mod toolbar;

use super::{
    color_picker::ColorPicker,
    map_generate_dialog::{GenerateCommand, MapGenerateDialog},
};
use crate::{
    arc::math::Vec2,
    content::{Blocks, ContentRegistry},
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    editor::{
        EditorTool, MapEditor,
        editor_gestures::EditorGestures,
        editor_renderer::EditorRenderer,
        editor_tool::{line_end, line_tiles},
    },
    entities::{CombatWorld, UnitCombatAccess},
    game::{Rules, State},
    graphics::draw::DrawList,
    maps::Map,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, rgba},
        menu_builder::MenuAssetSource,
    },
};
use block_selection::BlockSelection;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorCommand {
    Resize,
    SectorGenerate,
    Info,
    Waves,
    Locales,
    Assets,
    Save,
    Import,
    ImportMap,
    ImportFile,
    ImportImage,
    LoadMap(usize),
    Export,
    ExportMap,
    ExportImage,
    EditInGame,
    Playtest,
    Exit,
    Generate(GenerateCommand),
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
    ConfirmExit,
    CancelExit,
    Undo,
    Redo,
    Tool(EditorTool),
    Mode(EditorTool, i32),
    Brush,
    Team(u8),
    Grid,
    Floor,
    Terrain,
    Buildings,
    Rotate,
    Center,
}

pub struct MapEditorDialog {
    pub shown: bool,
    pub editor: MapEditor,
    pub renderer: EditorRenderer,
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
    confirming_exit: bool,
    pub tool: EditorTool,
    pub mode: i32,
    tool_modes: [i32; EditorTool::ALL.len()],
    mode_menu: Option<EditorTool>,
    mode_pressed: Option<EditorTool>,
    last_tool_click: Option<(EditorTool, i64)>,
    pub color_picker: ColorPicker,
    pub zoom: f32,
    pub offset: [f32; 2],
    pub grid: bool,
    pub mobile: bool,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    drawing: bool,
    last_tool: Option<(EditorTool, i32)>,
    before_pick: Option<(EditorTool, i32)>,
    last_saved_rules: Option<Rules>,
    start: (i32, i32),
    last: (i32, i32),
    brush_polygons: [Vec<Vec2>; MapEditor::BRUSH_SIZES.len()],
    gestures: EditorGestures,
    selection: BlockSelection,
    color_block: Option<ContentRef>,
}
impl MapEditorDialog {
    pub fn new(stone: ContentRef) -> Self {
        Self {
            shown: false,
            editor: MapEditor::new(stone),
            renderer: EditorRenderer::default(),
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
            confirming_exit: false,
            tool: EditorTool::Zoom,
            mode: -1,
            tool_modes: [-1; EditorTool::ALL.len()],
            mode_menu: None,
            mode_pressed: None,
            last_tool_click: None,
            color_picker: ColorPicker::default(),
            zoom: 1.0,
            offset: [0.0; 2],
            grid: false,
            mobile: false,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            drawing: false,
            last_tool: None,
            before_pick: None,
            last_saved_rules: None,
            start: (0, 0),
            last: (0, 0),
            brush_polygons: MapEditor::BRUSH_SIZES.map(map_view::brush_polygon),
            gestures: EditorGestures::default(),
            selection: BlockSelection::new(),
            color_block: None,
        }
    }
}
impl MapEditorDialog {
    pub fn show(&mut self) {
        self.shown = true;
        self.menu_shown = false;
        self.confirming_exit = false;
        self.mode_menu = None;
        self.mode_pressed = None;
        self.last_tool_click = None;
        self.saved = true;
        self.selection = BlockSelection::new();
        self.editor.clear_op();
    }
    /// The editInGame caller transfers the original Rules before installing its
    /// editor-mode copy; resumeEditing restores this same owned rules value.
    pub fn preserve_rules_for_edit_in_game(&mut self, rules: Rules) {
        self.last_saved_rules = Some(rules);
    }

    pub fn resume_editing(
        &mut self,
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        frame.set_state(world, access, State::Menu)?;
        // Source shownWithMap suppresses beginEdit(200, 200). show() here only
        // resets dialog/history state and leaves the canonical world untouched.
        self.show();
        frame.state.rules = match self.last_saved_rules.take() {
            Some(rules) => rules,
            None => Rules::default(),
        };
        self.saved = false;
        self.editor.invalidations.resized = Some((world.width(), world.height()));
        self.editor
            .invalidations
            .static_tiles
            .extend(world.tiles.iter().map(|tile| tile.pos()));
        self.editor
            .invalidations
            .block_tiles
            .extend(world.tiles.iter().map(|tile| tile.pos()));
        if !frame.services.headless {
            let blocks = frame.services.blocks.as_deref_mut().unwrap();
            for tile in &world.tiles {
                blocks.floor.recache_tile(tile.x as i32, tile.y as i32);
            }
        }
        Ok(())
    }

    pub fn begin_edit(&mut self, world: &mut World) {
        let stone = world.block_ref(Blocks::STONE);
        self.editor.begin_edit(world, 200, 200, stone);
        self.center();
        self.show();
    }
    pub fn begin_edit_map(
        &mut self,
        world: &mut World,
        registry: &ContentRegistry,
        map: &Map,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let stone = world.block_ref(Blocks::STONE);
        self.editor
            .begin_edit_map(world, registry, map, stone, combat, access, frame)?;
        self.center();
        self.show();
        Ok(())
    }
    pub fn center(&mut self) {
        self.offset = [0.0; 2];
    }
    /// MapView.act temporarily selects the eyedropper while Shift/Alt is held.
    /// Its release is independent of the right-button eraser's touchUp.
    pub fn set_pick_shortcut(&mut self, held: bool) {
        if !held {
            if let Some(previous) = self.before_pick.take() {
                if let Some(tool) = &mut self.last_tool {
                    *tool = previous;
                } else {
                    (self.tool, self.mode) = previous;
                }
            }
        } else if self.before_pick.is_none() && !self.drawing {
            self.before_pick = Some((self.tool, self.mode));
            self.tool = EditorTool::Pick;
            self.mode = -1;
        }
    }
    pub fn hide_completed(&mut self) {
        self.set_pick_shortcut(false);
        self.end_temporary_tool();
        self.drawing = false;
        self.pressed = None;
        self.renderer = EditorRenderer::default();
        self.gestures = EditorGestures::default();
        self.selection.unfocus();
        self.editor.clear_op();
        self.shown = false;
        self.menu_shown = false;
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
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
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
        let left = self.toolbar_width();
        Bounds::new(left, 0.0, self.width - left - self.selection_width(), self.height)
    }
    pub fn map_bounds(&self, world: &World) -> Bounds {
        let view = self.view_bounds();
        let width = view.width.min(view.height) * self.zoom;
        let height = width * world.height() as f32 / world.width() as f32;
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
        let ratio = 1.0 / (world.width() as f32 / world.height() as f32);
        let width = view.width.min(view.height) * self.zoom;
        let height = width * ratio;
        let x = (x - view.width / 2.0 + width / 2.0 - self.offset[0] * self.zoom) / width
            * world.width() as f32;
        let y = (y - view.height / 2.0 + height / 2.0 - self.offset[1] * self.zoom) / height
            * world.height() as f32;
        let half = if world.resolve_block(&self.editor.draw_block).size % 2 == 0
            && self.tool != EditorTool::Eraser
        {
            0.5
        } else {
            0.0
        };
        ((x - half) as i32, (y - half) as i32)
    }
    pub fn input(
        &mut self,
        event: UiInput,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Vec<EditorCommand>> {
        if self.color_picker.shown {
            self.input_color_picker(event, world);
            return Ok(Vec::new());
        }
        if self.generate.shown {
            let mut commands = Vec::new();
            for command in self.generate.input(event, world, frame.services.registry) {
                match command {
                    GenerateCommand::Apply => {
                        self.generate.hide();
                        self.editor.apply_filters(
                            world,
                            &mut self.generate.filters,
                            combat,
                            access,
                            frame,
                        )?;
                        self.saved = false;
                    }
                    command => commands.push(EditorCommand::Generate(command)),
                }
            }
            return Ok(commands);
        }
        let mut commands = Vec::new();
        match event {
            UiInput::EditorKey { .. } if self.menu_shown || self.confirming_exit => {}
            UiInput::EditorKey {
                key,
                control,
                shift,
            } => {
                // MapEditorDialog.doInput() samples Core.input every update.
                // The native scene sends the same edge event here, together
                // with the modifier state, so keyboard editing remains
                // available when the canvas owns the input focus.
                use crate::input::Key;

                if control {
                    match key {
                        Key::Z => {
                            if shift {
                                if self.editor.can_redo() {
                                    self.editor.redo(world, combat, access, frame)?;
                                    self.saved = false;
                                }
                            } else if self.editor.can_undo() {
                                self.editor.undo(world, combat, access, frame)?;
                                self.saved = false;
                            }
                        }
                        Key::Y => {
                            if self.editor.can_redo() {
                                self.editor.redo(world, combat, access, frame)?;
                                self.saved = false;
                            }
                        }
                        Key::S => commands.push(EditorCommand::Save),
                        Key::G => self.grid = !self.grid,
                        Key::Num1
                        | Key::Num2
                        | Key::Num3
                        | Key::Num4
                        | Key::Num5
                        | Key::Num6
                        | Key::Num7
                        | Key::Num8
                        | Key::Num9 => {
                            let index = match key {
                                Key::Num1 => 0,
                                Key::Num2 => 1,
                                Key::Num3 => 2,
                                Key::Num4 => 3,
                                Key::Num5 => 4,
                                Key::Num6 => 5,
                                Key::Num7 => 6,
                                Key::Num8 => 7,
                                Key::Num9 => 8,
                                _ => unreachable!(),
                            };
                            if index < self.tool.modes().len() {
                                self.set_mode(self.tool, index as i32);
                            }
                        }
                        _ => {}
                    }
                } else {
                    match key {
                        Key::V => self.select_tool(EditorTool::Zoom),
                        Key::I => self.select_tool(EditorTool::Pick),
                        Key::L => self.select_tool(EditorTool::Line),
                        Key::B => self.select_tool(EditorTool::Pencil),
                        Key::E => self.select_tool(EditorTool::Eraser),
                        Key::G => self.select_tool(EditorTool::Fill),
                        Key::R => self.select_tool(EditorTool::Spray),
                        _ => {}
                    }
                }

                // Rotation is intentionally outside the Ctrl branch.  The
                // Java implementation selects spray/eraser and rotates on the
                // same R/E key edge, including when Ctrl is held.
                match key {
                    Key::R => self.editor.rotation = (self.editor.rotation + 1) % 4,
                    Key::E => self.editor.rotation = (self.editor.rotation + 3) % 4,
                    _ => {}
                }
            }
            UiInput::PointerMoved { x, y } => {
                let previous = self.pointer;
                self.pointer = [x, y];
                if self.pressed == Some(Hit::Brush) {
                    self.drag_brush(x);
                }
                if self.drawing {
                    let next = self.project(world);
                    if self.tool == EditorTool::Zoom && !self.gestures.pinching() {
                        self.offset[0] += (x - previous[0]) / self.zoom;
                        self.offset[1] += (y - previous[1]) / self.zoom;
                    } else if self.tool.draggable() && next != self.last {
                        self.saved = false;
                        for (x, y) in line_tiles(self.last, next) {
                            self.tool.touched(
                                &mut self.editor,
                                world,
                                x,
                                y,
                                self.mode,
                                combat,
                                access,
                                frame,
                            )?;
                        }
                    }
                    self.last = if self.tool == EditorTool::Line {
                        line_end(self.start, next, self.mode)
                    } else {
                        next
                    };
                }
            }
            UiInput::KeyEscape => {
                if self.confirming_exit {
                    self.confirming_exit = false;
                } else {
                    self.menu_shown = !self.menu_shown;
                }
            }
            UiInput::PointerRightDown | UiInput::PointerMiddleDown => {
                if matches!(event, UiInput::PointerRightDown) && !self.mobile {
                    if let Some(Hit::Tool(tool)) = self.hit() {
                        if !tool.modes().is_empty() {
                            self.mode_pressed = Some(tool);
                        }
                    }
                }
                if !self.menu_shown
                    && !self.confirming_exit
                    && self.last_tool.is_none()
                    && self
                        .view_bounds()
                        .contains(self.pointer[0], self.pointer[1])
                    && self.hit().is_none()
                {
                    self.last_tool = Some((self.tool, self.mode));
                    let tool = if matches!(event, UiInput::PointerMiddleDown) {
                        EditorTool::Zoom
                    } else {
                        EditorTool::Eraser
                    };
                    self.select_tool(tool);
                    return self.input(UiInput::PointerDown, world, combat, access, frame);
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                if self.pressed == Some(Hit::Brush) {
                    self.drag_brush(self.pointer[0]);
                }
                if self.pressed.is_none()
                    && !self.menu_shown
                    && !self.confirming_exit
                    && self
                        .view_bounds()
                        .contains(self.pointer[0], self.pointer[1])
                {
                    self.drawing = true;
                    self.start = self.project(world);
                    self.last = self.start;
                    self.tool.touched(
                        &mut self.editor,
                        world,
                        self.start.0,
                        self.start.1,
                        self.mode,
                        combat,
                        access,
                        frame,
                    )?;
                    if self.tool.edits() {
                        self.saved = false;
                    } else if self.tool == EditorTool::Pick
                        && world.tile(self.start.0, self.start.1).is_some()
                    {
                        // editorPicked can change the value without changing the block.
                        self.selection.picked();
                    }
                }
            }
            UiInput::PointerRightUp => {
                if let Some(tool) = self.mode_pressed.take() {
                    if self.hit() == Some(Hit::Tool(tool)) {
                        self.mode_menu = Some(tool);
                    }
                }
                if self.tool == EditorTool::Eraser {
                    self.end_temporary_tool();
                }
            }
            UiInput::PointerUp => {
                if self.last_tool.is_some() {
                    return Ok(commands);
                }
                if self.drawing {
                    self.drawing = false;
                    if self.tool == EditorTool::Line {
                        let end = self.project(world);
                        self.tool.touched_line(
                            &mut self.editor,
                            world,
                            self.start,
                            end,
                            self.mode,
                            combat,
                            access,
                            frame,
                        )?;
                        self.saved = false;
                    }
                    self.editor.flush_op();
                }
                let pressed = self.pressed.take();
                if pressed != self.hit() {
                    return Ok(commands);
                }
                match pressed {
                    Some(Hit::Menu) => {
                        self.mode_menu = None;
                        self.menu_shown = true;
                    }
                    Some(Hit::Back) => self.menu_shown = false,
                    Some(Hit::Save) => commands.push(EditorCommand::Save),
                    Some(Hit::Info) => commands.push(EditorCommand::Info),
                    Some(Hit::Resize) => commands.push(EditorCommand::Resize),
                    Some(Hit::SectorGenerate) => commands.push(EditorCommand::SectorGenerate),
                    Some(Hit::Generate) => {
                        self.generate.show(world, self.mobile);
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
                        self.menu_shown = false;
                        self.confirming_exit = true;
                    }
                    Some(Hit::ConfirmExit) => {
                        self.confirming_exit = false;
                        commands.push(EditorCommand::Exit);
                    }
                    Some(Hit::CancelExit) => self.confirming_exit = false,
                    Some(Hit::Undo) if self.editor.can_undo() => {
                        self.editor.undo(world, combat, access, frame)?;
                        self.saved = false;
                    }
                    Some(Hit::Redo) if self.editor.can_redo() => {
                        self.editor.redo(world, combat, access, frame)?;
                        self.saved = false;
                    }
                    Some(Hit::Tool(tool)) => self.click_tool(tool),
                    Some(Hit::Mode(tool, mode)) => {
                        let next = if self.mode_for(tool) == mode { -1 } else { mode };
                        self.set_mode(tool, next);
                        self.mode_menu = None;
                    }
                    Some(Hit::Center) => self.center(),
                    Some(Hit::Team(team)) => self.editor.draw_team = team,
                    Some(Hit::Grid) => self.grid = !self.grid,
                    Some(Hit::Floor) => self.editor.show_floor = !self.editor.show_floor,
                    Some(Hit::Terrain) => self.editor.show_terrain = !self.editor.show_terrain,
                    Some(Hit::Buildings) => {
                        self.editor.show_buildings = !self.editor.show_buildings
                    }
                    Some(Hit::Rotate) => self.editor.rotation = (self.editor.rotation + 1) % 4,
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(commands)
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        world: &World,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        list.color = rgba(0x000000ff);
        list.rect(0.0, 0.0, self.width, self.height);
        self.draw_map_view(list, world, assets);
        self.draw_selection(list, world, bundle, styles, metrics, assets);
        self.draw_toolbar(list, bundle, styles, metrics);
        list.reset();
        if self.generate.shown {
            self.generate.draw(list, world, bundle, styles, metrics);
        }
        if self.color_picker.shown {
            self.color_picker.draw(list, bundle, styles);
        }
    }
}
