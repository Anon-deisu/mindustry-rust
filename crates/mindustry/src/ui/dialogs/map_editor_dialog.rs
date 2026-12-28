// Source: core/src/mindustry/editor/MapEditorDialog.java
// Source: core/src/mindustry/editor/MapView.java
use super::{
    color_picker::ColorPicker,
    map_generate_dialog::{GenerateCommand, MapGenerateDialog, button},
};
use crate::{
    content::{Blocks, ContentRegistry},
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    editor::{EditorTool, MapEditor, editor_tool::line_tiles},
    entities::{CombatWorld, UnitCombatAccess},
    game::{Rules, State},
    graphics::draw::{DrawList, FontKind, align},
    io::type_io::Object,
    maps::Map,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE, rgba},
        fonts::icon_code,
        grid_image::GridImage,
    },
    world::blocks::environment::runtime::EnvironmentBlock,
};
use std::rc::Rc;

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
    Undo,
    Redo,
    Tool(EditorTool),
    Mode(i32),
    Brush(usize),
    Team(u8),
    Block(ContentRef),
    Grid,
    Floor,
    Terrain,
    Buildings,
    Rotate,
    Color,
    Search,
}

pub struct MapEditorDialog {
    pub shown: bool,
    pub editor: MapEditor,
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
    pub tool: EditorTool,
    pub mode: i32,
    pub color_picker: ColorPicker,
    pub zoom: f32,
    pub offset: [f32; 2],
    pub grid: bool,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    drawing: bool,
    last_tool: Option<(EditorTool, i32)>,
    last_saved_rules: Option<Rules>,
    start: (i32, i32),
    last: (i32, i32),
    search: String,
    focused: Option<Hit>,
    block_scroll: f32,
    color_block: Option<crate::ctype::ContentRef>,
}
impl MapEditorDialog {
    pub fn new(stone: ContentRef) -> Self {
        Self {
            shown: false,
            editor: MapEditor::new(stone),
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
            tool: EditorTool::Zoom,
            mode: -1,
            color_picker: ColorPicker::default(),
            zoom: 1.0,
            offset: [0.0; 2],
            grid: false,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            drawing: false,
            last_tool: None,
            last_saved_rules: None,
            start: (0, 0),
            last: (0, 0),
            search: String::new(),
            focused: None,
            block_scroll: 0.0,
            color_block: None,
        }
    }
}
impl MapEditorDialog {
    pub fn show(&mut self) {
        self.shown = true;
        self.menu_shown = false;
        self.saved = true;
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
        self.zoom = 1.0;
    }
    /// Search is a native-text-free field in the canvas scene; expose its
    /// focus state so desktop shortcuts do not consume typed search letters.
    pub fn has_keyboard_focus(&self) -> bool {
        self.focused.is_some()
    }
    pub fn hide_completed(&mut self) {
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
        Bounds::new(
            122.0 * self.scale,
            74.0 * self.scale,
            self.width - 430.0 * self.scale,
            self.height - 74.0 * self.scale,
        )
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
    fn blocks(&self, world: &World) -> Vec<ContentRef> {
        let search = self.search.to_lowercase();
        world
            .blocks
            .iter()
            .filter(|block| {
                block.in_editor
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
            .map(|block| block.reference())
            .collect()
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
                out.push((
                    hit,
                    Bounds::new(
                        self.width / 2.0 - 185.0 * s + (slot % 2) as f32 * 190.0 * s,
                        self.height / 2.0 + 160.0 * s - (slot / 2) as f32 * 65.0 * s,
                        180.0 * s,
                        60.0 * s,
                    ),
                    label.into(),
                ));
            }
            out.push((
                Hit::SectorGenerate,
                Bounds::new(
                    self.width / 2.0 - 185.0 * s,
                    self.height / 2.0 - 100.0 * s,
                    370.0 * s,
                    60.0 * s,
                ),
                "@editor.sectorgenerate".into(),
            ));
            out.push((
                Hit::Exit,
                Bounds::new(
                    self.width / 2.0 - 185.0 * s,
                    self.height / 2.0 - 165.0 * s,
                    370.0 * s,
                    60.0 * s,
                ),
                "@quit".into(),
            ));
            out.push((
                Hit::Back,
                Bounds::new(
                    self.width / 2.0 - 105.0 * s,
                    self.height / 2.0 - 235.0 * s,
                    210.0 * s,
                    64.0 * s,
                ),
                "@back".into(),
            ));
            return out;
        }
        for (index, tool) in EditorTool::ALL.into_iter().enumerate() {
            out.push((
                Hit::Tool(tool),
                Bounds::new(
                    (index % 2) as f32 * 60.0 * s,
                    self.height - (index / 2 + 1) as f32 * 60.0 * s,
                    58.0 * s,
                    58.0 * s,
                ),
                format!("@tool.{}.name", tool.name()),
            ));
        }
        let modes = self.tool.modes();
        if !modes.is_empty() {
            out.push((
                Hit::Mode(-1),
                Bounds::new(0.0, self.height - 286.0 * s, 118.0 * s, 42.0 * s),
                "-".into(),
            ));
            for (index, mode) in modes.iter().enumerate() {
                out.push((
                    Hit::Mode(index as i32),
                    Bounds::new(
                        0.0,
                        self.height - (330.0 + index as f32 * 44.0) * s,
                        118.0 * s,
                        42.0 * s,
                    ),
                    format!("@toolmode.{mode}"),
                ));
            }
        }
        for (index, size) in MapEditor::BRUSH_SIZES.into_iter().enumerate() {
            out.push((
                Hit::Brush(index),
                Bounds::new(
                    (index % 3) as f32 * 40.0 * s,
                    82.0 * s + (index / 3) as f32 * 40.0 * s,
                    38.0 * s,
                    38.0 * s,
                ),
                format!("{size}"),
            ));
        }
        for (index, (hit, label)) in [
            (Hit::Menu, "@menu"),
            (Hit::Undo, "@editor.undo"),
            (Hit::Redo, "@editor.redo"),
            (Hit::Grid, "@editor.grid"),
            (Hit::Floor, "@editor.showfloor"),
            (Hit::Terrain, "@editor.showterrain"),
            (Hit::Buildings, "@editor.showblocks"),
            (Hit::Rotate, "@editor.rotate"),
        ]
        .into_iter()
        .enumerate()
        {
            out.push((
                hit,
                Bounds::new(index as f32 * 105.0 * s, 8.0 * s, 101.0 * s, 58.0 * s),
                label.into(),
            ));
        }
        for team in 0..6 {
            out.push((
                Hit::Team(team),
                Bounds::new(
                    self.width - 302.0 * s + team as f32 * 50.0 * s,
                    74.0 * s,
                    48.0 * s,
                    48.0 * s,
                ),
                String::new(),
            ));
        }
        out.push((
            Hit::Search,
            Bounds::new(
                self.width - 302.0 * s,
                self.height - 54.0 * s,
                300.0 * s,
                52.0 * s,
            ),
            self.search.clone(),
        ));
        for (index, block) in self.blocks(world).into_iter().enumerate() {
            let bounds = Bounds::new(
                self.width - 302.0 * s + (index % 6) as f32 * 50.0 * s,
                self.height - 108.0 * s - (index / 6) as f32 * 50.0 * s + self.block_scroll,
                50.0 * s,
                50.0 * s,
            );
            if bounds.y >= 128.0 * s && bounds.y + bounds.height <= self.height - 54.0 * s {
                out.push((Hit::Block(block), bounds, String::new()));
            }
        }
        if matches!(
            world
                .environment
                .definitions
                .get(&self.editor.draw_block.object_id())
                .map(|definition| definition.borrow())
                .as_deref(),
            Some(EnvironmentBlock::ColoredFloor(_) | EnvironmentBlock::ColoredWall(_))
        ) {
            out.push((
                Hit::Color,
                Bounds::new(122.0 * s, self.height - 52.0 * s, 50.0 * s, 50.0 * s),
                "@color".into(),
            ));
        }
        out
    }
    fn hit(&self, world: &World) -> Option<Hit> {
        self.controls(world)
            .into_iter()
            .find(|(_, bounds, _)| bounds.contains(self.pointer[0], self.pointer[1]))
            .map(|(hit, _, _)| hit)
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
            if let Some(color) = self.color_picker.input(event) {
                let block = self.color_block.take().unwrap();
                world.resolve_block_mut(&block).last_config =
                    Some(Rc::new(Object::Integer(color.rgba() as i32)));
            }
            return Ok(Vec::new());
        }
        if self.generate.shown {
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
                        self.generate.shown = false;
                        self.saved = false;
                    }
                    GenerateCommand::Copy => commands.push(EditorCommand::CopyFilters),
                    GenerateCommand::Paste => commands.push(EditorCommand::PasteFilters),
                    GenerateCommand::Store => unreachable!(),
                    GenerateCommand::Reset => {
                        unreachable!("The applied generator has no reset menu item")
                    }
                }
            }
            return Ok(commands);
        }
        let mut commands = Vec::new();
        match event {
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
                                self.mode = index as i32;
                            }
                        }
                        _ => {}
                    }
                } else {
                    match key {
                        Key::V => {
                            self.tool = EditorTool::Zoom;
                            self.mode = -1;
                        }
                        Key::I => {
                            self.tool = EditorTool::Pick;
                            self.mode = -1;
                        }
                        Key::L => {
                            self.tool = EditorTool::Line;
                            self.mode = -1;
                        }
                        Key::B => {
                            self.tool = EditorTool::Pencil;
                            self.mode = -1;
                        }
                        Key::E => {
                            self.tool = EditorTool::Eraser;
                            self.mode = -1;
                        }
                        Key::G => {
                            self.tool = EditorTool::Fill;
                            self.mode = -1;
                        }
                        Key::R => {
                            self.tool = EditorTool::Spray;
                            self.mode = -1;
                        }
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
                if self.drawing {
                    let next = self.project(world);
                    if self.tool == EditorTool::Zoom {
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
                    self.last = next;
                }
            }
            UiInput::Scroll { amount } => {
                if self.pointer[0] >= self.width - 302.0 * self.scale {
                    self.block_scroll = (self.block_scroll + amount * 40.0 * self.scale).max(0.0);
                } else {
                    self.zoom = (self.zoom + amount / 10.0 * self.zoom).clamp(0.2, 20.0);
                }
            }
            UiInput::KeyEscape => {
                self.menu_shown = !self.menu_shown;
                self.focused = None;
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
            UiInput::PointerRightDown => {
                if !self.menu_shown
                    && self
                        .view_bounds()
                        .contains(self.pointer[0], self.pointer[1])
                    && self.hit(world).is_none()
                {
                    self.last_tool = Some((self.tool, self.mode));
                    self.tool = EditorTool::Eraser;
                    self.mode = -1;
                    return self.input(UiInput::PointerDown, world, combat, access, frame);
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(world);
                self.focused = self
                    .pressed
                    .as_ref()
                    .filter(|hit| matches!(hit, Hit::Search))
                    .cloned();
                if self.pressed.is_none()
                    && !self.menu_shown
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
                    }
                }
            }
            UiInput::PointerRightUp => {
                if let Some((tool, mode)) = self.last_tool.take() {
                    self.drawing = false;
                    self.editor.flush_op();
                    self.tool = tool;
                    self.mode = mode;
                    self.pressed = None;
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
                        self.generate.show(world);
                        self.menu_shown = false;
                    }
                    Some(Hit::Import) => commands.push(EditorCommand::Import),
                    Some(Hit::Export) => commands.push(EditorCommand::Export),
                    Some(Hit::EditInGame) => {
                        self.menu_shown = false;
                        commands.push(EditorCommand::EditInGame);
                    }
                    Some(Hit::Playtest) => commands.push(EditorCommand::Playtest),
                    Some(Hit::Exit) => commands.push(EditorCommand::Exit),
                    Some(Hit::Undo) if self.editor.can_undo() => {
                        self.editor.undo(world, combat, access, frame)?;
                        self.saved = false;
                    }
                    Some(Hit::Redo) if self.editor.can_redo() => {
                        self.editor.redo(world, combat, access, frame)?;
                        self.saved = false;
                    }
                    Some(Hit::Tool(tool)) => {
                        self.tool = tool;
                        self.mode = -1;
                    }
                    Some(Hit::Mode(mode)) => self.mode = mode,
                    Some(Hit::Brush(index)) => {
                        self.editor.brush_size = MapEditor::BRUSH_SIZES[index]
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
    pub fn draw(&self, list: &mut DrawList, world: &World, bundle: &Bundle, styles: &Styles) {
        list.color = rgba(0x000000ff);
        list.rect(0.0, 0.0, self.width, self.height);
        if world.width() != 0 && world.height() != 0 {
            let bounds = self.map_bounds(world);
            let unit = bounds.width / world.width() as f32;
            list.push_clip(self.view_bounds().rect());
            let air = world.block_ref(Blocks::AIR);
            for tile in &world.tiles {
                let x = bounds.x + (tile.x as f32 + 0.5) * unit;
                let y = bounds.y + (tile.y as f32 + 0.5) * unit;
                if self.editor.show_floor {
                    for reference in [&tile.floor, &tile.overlay] {
                        if reference == &air {
                            continue;
                        }
                        list.color = world
                            .environment
                            .minimap_color(tile, reference)
                            .map_or(WHITE, |color| rgba(color as u32));
                        if let Some(icon) = &world.resolve_block(reference).content.full_icon {
                            list.sprite(&icon.name, x, y, unit, unit, 0.0);
                        }
                    }
                }
                let block = world.resolve_block(&tile.block);
                if tile.block == air
                    || (block.synthetic() && !self.editor.show_buildings)
                    || (!block.synthetic() && !self.editor.show_terrain)
                {
                    continue;
                }
                let building = world.build(tile.x as i32, tile.y as i32);
                if building.is_some_and(|build| build.tile != tile.pos()) {
                    continue;
                }
                let offset = block.offset / crate::world::TILE_SIZE * unit;
                list.color = world
                    .environment
                    .minimap_color(tile, &tile.block)
                    .map_or(WHITE, |color| rgba(color as u32));
                if let Some(icon) = &block.content.full_icon {
                    let rotation = if block.rotate {
                        building.map_or(0.0, |build| build.rotation as f32 * 90.0)
                    } else {
                        0.0
                    };
                    list.sprite(
                        &icon.name,
                        x + offset,
                        y + offset,
                        block.size as f32 * unit,
                        block.size as f32 * unit,
                        rotation,
                    );
                }
                if let Some(build) = building {
                    list.color = crate::game::Team::get(build.team as i32).color;
                    list.sprite(
                        "block-border",
                        x + offset,
                        y + offset,
                        block.size as f32 * unit,
                        block.size as f32 * unit,
                        0.0,
                    );
                }
            }
            if self.grid {
                list.color = rgba(0xffffff55);
                GridImage::new(world.width(), world.height()).draw(list, bounds);
            }
            list.pop_clip();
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
        for (hit, bounds, label) in self.controls(world) {
            let checked = match &hit {
                Hit::Tool(tool) => self.tool == *tool,
                Hit::Mode(mode) => self.mode == *mode,
                Hit::Brush(index) => self.editor.brush_size == MapEditor::BRUSH_SIZES[*index],
                Hit::Team(team) => self.editor.draw_team == *team,
                Hit::Block(block) => &self.editor.draw_block == block,
                Hit::Grid => self.grid,
                Hit::Floor => self.editor.show_floor,
                Hit::Terrain => self.editor.show_terrain,
                Hit::Buildings => self.editor.show_buildings,
                _ => false,
            };
            button(
                list,
                styles,
                bounds,
                self.scale,
                self.pressed.as_ref() == Some(&hit),
                checked,
                bounds.contains(self.pointer[0], self.pointer[1]),
            );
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
        list.reset();
        if self.generate.shown {
            self.generate.draw(list, world, bundle, styles);
        }
        if self.color_picker.shown {
            self.color_picker.draw(list, bundle, styles);
        }
    }
}
