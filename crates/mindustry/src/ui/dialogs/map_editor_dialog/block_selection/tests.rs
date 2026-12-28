use super::*;
use crate::{
    arc::scene::ui::text_field::TextFieldInput,
    editor::EditorTool,
    graphics::draw::{Primitive, RegionSource, TextureRegion},
    ui::element::TextFieldLayout,
    world::{
        BlockClass, BlockStore, Definition, Tile, Tiles,
        blocks::environment::{ColoredFloor, ColoredWall, EnvironmentRuntime},
    },
};

struct Assets;
impl RegionSource for Assets {
    fn region(&self, name: &str) -> TextureRegion {
        TextureRegion::new(name, 32.0, 32.0)
    }
    fn has_region(&self, name: &str) -> bool {
        name != "error"
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.has_region(&region.name)
    }
}
impl MenuAssetSource for Assets {
    fn drawable_padding(&self, _: &str) -> [f32; 4] {
        [4.0; 4]
    }
    fn glyph_min_size(&self, _: char, _: FontKind) -> f32 {
        32.0
    }
}
impl TextMetrics for Assets {
    fn width(&self, text: &str, _: FontKind, scale: f32) -> f32 {
        text.len() as f32 * 10.0 * scale
    }
    fn line_height(&self, _: FontKind, scale: f32) -> f32 {
        24.0 * scale
    }
    fn wrapped_height(&self, text: &str, font: FontKind, scale: f32, width: f32) -> f32 {
        (self.width(text, font, scale) / width).ceil() * self.line_height(font, scale)
    }
    fn has_glyph(&self, character: u16, _: FontKind) -> bool {
        character >= 32
    }
    fn text_field_layout(&self, text: &[u16], font: FontKind, scale: f32) -> TextFieldLayout {
        TextFieldLayout {
            positions: (0..=text.len()).map(|i| i as f32 * 10.0 * scale).collect(),
            font_offset: 0.0,
            cursor_x: 0.0,
            cap_height: 16.0 * scale,
            descent: -4.0 * scale,
            line_height: self.line_height(font, scale),
        }
    }
}

struct Scene {
    world: World,
    dialog: MapEditorDialog,
    styles: Styles,
}
impl Scene {
    fn new() -> Self {
        let mut blocks = BlockStore::new();
        let air = blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut world = World::new(blocks, 0, 0);
        world.tiles = Tiles::new(1, 1, air.clone());
        let mut dialog = MapEditorDialog::new(air);
        dialog.resize(1280.0, 800.0, 1.0);
        dialog.show();
        Self {
            world,
            dialog,
            styles: Styles::load(),
        }
    }

    fn add(&mut self, class: BlockClass, name: &str) -> ContentRef {
        let mut block = Block::new(self.world.blocks.len() as i16, name);
        block.ui_icon = Some(Assets.region(name));
        let air = self.world.block_ref(0);
        let definition = match class {
            BlockClass::CharacterOverlay => {
                EnvironmentBlock::CharacterOverlay(CharacterOverlay::new(&mut block, &air))
            }
            BlockClass::RuneOverlay => {
                EnvironmentBlock::RuneOverlay(RuneOverlay::new(&mut block, &air))
            }
            BlockClass::ColoredFloor => {
                EnvironmentBlock::ColoredFloor(ColoredFloor::new(&mut block, &air))
            }
            BlockClass::ColoredWall => EnvironmentBlock::ColoredWall(ColoredWall::new(&mut block)),
            BlockClass::Block => return self.world.blocks.declare(block, class),
            _ => unreachable!(),
        };
        let reference = self.world.blocks.declare(block, class);
        self.world.environment.definitions.insert(
            reference.object_id(),
            Definition::new(reference.clone(), definition),
        );
        reference
    }

    fn layout(&mut self) {
        self.dialog
            .layout_selection(&self.world, &self.styles, &Assets, &Assets);
    }

    fn input(&mut self, event: UiInput) -> Vec<TextFieldCommand> {
        self.dialog
            .input_selection(&event, &self.world, &self.styles, &Assets, &Assets)
            .unwrap()
            .unwrap()
    }

    fn click(&mut self, b: Bounds) {
        self.dialog.pointer = [b.x + b.width / 2.0, b.y + b.height / 2.0];
        self.input(UiInput::PointerDown);
        self.input(UiInput::PointerUp);
    }

    fn select(&mut self, reference: &ContentRef) {
        self.layout();
        let bounds = self
            .dialog
            .cells()
            .find(|(button, _)| &button.block == reference)
            .unwrap()
            .1;
        self.click(bounds);
        assert_eq!(&self.dialog.editor.draw_block, reference);
    }

    fn field(&self) -> &TextField {
        let Config::Field(field) = &self.dialog.selection.config else {
            panic!()
        };
        field
    }

    fn value(&self, reference: &ContentRef) -> Option<i32> {
        match &*self.world.environment.definitions[&reference.object_id()].borrow() {
            EnvironmentBlock::CharacterOverlay(value) => value.last_config,
            EnvironmentBlock::RuneOverlay(value) => value.last_config,
            _ => unreachable!(),
        }
    }
}

#[test]
fn editing_overlay_fields_updates_the_actual_definitions_and_obeys_arc_validation() {
    let mut scene = Scene::new();
    let letter = scene.add(BlockClass::CharacterOverlay, "character");
    let rune = scene.add(BlockClass::RuneOverlay, "rune");
    scene.select(&letter);
    assert_eq!(scene.field().text().unwrap(), "A");
    scene.click(scene.field().bounds);
    let field_id = scene.dialog.focused_text_field_id().unwrap();
    scene.input(UiInput::SelectAll);
    scene.input(UiInput::TextField(TextFieldInput::ClipboardPasteUtf16 {
        field_id,
        text: "bx".encode_utf16().collect(),
    }));
    assert_eq!(scene.field().text().unwrap(), "b");
    assert!(scene.field().is_valid());
    assert_eq!(scene.value(&letter), Some(1));
    scene.input(UiInput::KeyBackspace);
    assert!(!scene.field().is_valid());
    assert_eq!(scene.value(&letter), Some(1));
    scene.input(UiInput::Text("q".into()));
    scene.input(UiInput::KeyTab);
    assert!(scene.dialog.selection.search.focused());
    scene.select(&rune);
    assert!(!scene.dialog.has_keyboard_focus());
    assert_eq!(scene.field().text().unwrap(), "0");
    scene.click(scene.field().bounds);
    scene.input(UiInput::SelectAll);
    scene.input(UiInput::Text("108".into()));
    assert_eq!(scene.value(&rune), Some(108));
    assert!(scene.field().is_valid());
    scene.input(UiInput::KeyBackspace);
    scene.input(UiInput::Text("9".into()));
    assert_eq!(scene.value(&rune), Some(109));
    assert!(!scene.field().is_valid());
    scene.input(UiInput::KeyEscape);
    assert!(!scene.dialog.has_keyboard_focus());
    assert!(!scene.dialog.menu_shown);
    scene.select(&letter);
    assert_eq!(scene.field().text().unwrap(), "Q");
    assert!(scene.dialog.saved);
}

#[test]
fn same_block_eyedropper_refreshes_the_field_and_paints_rotated_tile_glyph() {
    let mut scene = Scene::new();
    let letter = scene.add(BlockClass::CharacterOverlay, "letter");
    let air = scene.world.block_ref(0);
    let mut tile = Tile::with_editor_blocks(0, 0, air.clone(), letter.clone(), air);
    tile.overlay_data = CharacterOverlay::encode(25, 3);
    scene.world.tiles.set(0, 0, tile);
    scene.select(&letter);
    scene.dialog.tool = EditorTool::Pencil;
    scene.dialog.mode = 1;
    scene.dialog.set_pick_shortcut(true);
    assert_eq!(scene.dialog.tool, EditorTool::Pick);
    EnvironmentRuntime::editor_picked(&mut scene.world, 0, &letter);
    scene.dialog.selection.picked();
    scene.dialog.set_pick_shortcut(false);
    assert_eq!(
        (scene.dialog.tool, scene.dialog.mode),
        (EditorTool::Pencil, 1)
    );
    scene.layout();
    assert_eq!(scene.field().text().unwrap(), "Z");
    let mut bundle = Bundle::default();
    for key in [
        "players.search",
        "menu",
        "editor.showfloor",
        "editor.showterrain",
        "editor.showblocks",
    ] {
        bundle.put(key, key);
    }
    scene.dialog.tool = EditorTool::Zoom;
    let mut list = DrawList::new();
    scene.dialog.draw(
        &mut list,
        &scene.world,
        &bundle,
        &scene.styles,
        &Assets,
        &Assets,
    );
    assert!(list.commands.iter().any(|command| matches!(
        &command.primitive, Primitive::Sprite { region, rotation, .. }
        if region == "character-overlay25" && *rotation == 270.0
    )));
}

#[test]
fn color_picker_masks_flags_and_only_ok_commits_to_the_selected_block() {
    let mut scene = Scene::new();
    let floor = scene.add(BlockClass::ColoredFloor, "floor");
    let wall = scene.add(BlockClass::ColoredWall, "wall");
    let stone = scene.add(BlockClass::Block, "stone");
    scene.layout();
    let initial_height = scene.dialog.selection.grid.height;
    for target in [&floor, &wall] {
        scene.world.resolve_block_mut(target).last_config =
            Some(Rc::new(Object::Integer(0x12345602)));
        scene.select(target);
        let color = scene.dialog.selection.color;
        assert_eq!(color.width, 250.0);
        assert!(color.x >= scene.dialog.selection.grid.x);
        assert_eq!(scene.dialog.selection.grid.height, initial_height - 64.0);
        scene.click(color);
        assert_eq!(scene.dialog.color_picker.current.rgba(), 0x123456ff);
        scene
            .dialog
            .input_color_picker(UiInput::KeyEscape, &mut scene.world);
        assert!(scene.dialog.color_block.is_none());
        assert!(matches!(
            scene.world.resolve_block(target).last_config.as_deref(),
            Some(Object::Integer(0x12345602))
        ));
        scene.click(color);
        scene.dialog.color_picker.current = rgba(0x112233ff);
        for event in [
            UiInput::PointerMoved { x: 700.0, y: 160.0 },
            UiInput::PointerDown,
            UiInput::PointerUp,
        ] {
            scene.dialog.input_color_picker(event, &mut scene.world);
        }
        assert!(matches!(
            scene.world.resolve_block(target).last_config.as_deref(),
            Some(Object::Integer(0x112233ff))
        ));
    }
    scene.select(&stone);
    assert!(matches!(scene.dialog.selection.config, Config::Empty));
    assert_eq!(scene.dialog.selection.grid.height, initial_height);
}

#[test]
fn selection_resizes_clips_tooltips_and_filters_editor_blocks() {
    let mut scene = Scene::new();
    let rune = scene.add(BlockClass::RuneOverlay, "Rune Overlay");
    let hidden = scene.add(BlockClass::Block, "Debug");
    scene.world.resolve_block_mut(&hidden).build_visibility = BuildVisibility::DebugOnly;
    for i in 0..96 {
        scene.add(BlockClass::Block, &format!("Rock {i}"));
    }
    scene.layout();
    assert_eq!(scene.dialog.selection.blocks.len(), 97);
    assert_eq!(scene.dialog.selection.blocks.last().unwrap().block, rune);
    let grid = scene.dialog.selection.grid;
    scene.dialog.pointer = [grid.x + 10.0, grid.y + 30.0];
    scene.input(UiInput::Scroll { amount: -100.0 });
    assert_eq!(scene.dialog.selection.scroll, scene.dialog.scroll_max());
    let targets = scene.dialog.block_tooltip_targets();
    assert_eq!(targets.last().unwrap().tooltip.text(), "Rune Overlay");
    assert!(targets.iter().all(|target| target.bounds.y >= grid.y
        && target.bounds.y + target.bounds.height <= grid.y + grid.height));
    scene.click(scene.dialog.selection.search.bounds);
    scene.input(UiInput::Text("  rune   OVER  ".into()));
    scene.layout();
    assert_eq!(scene.dialog.selection.scroll, 0.0);
    assert_eq!(scene.dialog.selection.blocks.len(), 1);
    scene.select(&rune);
    scene.dialog.resize(1920.0, 1080.0, 1.5);
    scene.layout();
    assert_eq!(scene.field().bounds.width, 225.0);
    assert_eq!(
        scene.field().bounds.y,
        scene.dialog.selection.grid.y + scene.dialog.selection.grid.height
    );
    scene.world.resolve_block_mut(&rune).editor_configurable = false;
    scene.dialog.rebuild_block_selection();
    scene.layout();
    assert!(matches!(scene.dialog.selection.config, Config::Empty));
}
