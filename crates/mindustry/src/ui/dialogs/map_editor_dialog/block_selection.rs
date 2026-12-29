// Source: core/src/mindustry/editor/MapEditorDialog.java (addBlockSelection, rebuildBlockSelection)
// Source: core/src/mindustry/ui/fragments/HudFragment.java (shared editor table)
// Source: core/src/mindustry/world/blocks/environment/{ColoredFloor,ColoredWall,CharacterOverlay,RuneOverlay}.java
use super::MapEditorDialog;
use crate::{
    arc::{
        graphics::Color,
        scene::ui::{
            text_field::{TextField, TextFieldCommand, TextFieldStyle},
            tooltip::{Tooltip, TooltipTarget},
        },
    },
    core::World,
    ctype::ContentRef,
    graphics::draw::{DrawList, FontKind, align},
    io::type_io::Object,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
        icon_draw,
        menu_builder::MenuAssetSource,
    },
    world::{
        Block,
        blocks::{
            distribution::runtime::LogisticsBlock,
            environment::{CharacterOverlay, EnvironmentBlock, RuneOverlay},
        },
        meta::BuildVisibility,
    },
};
use std::{io, rc::Rc};

#[cfg(test)]
mod tests;

pub(crate) enum Config {
    Empty,
    Color,
    Field(TextField),
}

impl Config {
    pub(crate) fn build(world: &World, selected: &ContentRef, metrics: &impl TextMetrics) -> Self {
        let block = world.resolve_block(selected);
        if !block.editor_configurable {
            return Self::Empty;
        }
        let Some(definition) = world.environment.definitions.get(&selected.object_id()) else {
            return Self::Empty;
        };
        let data = match block.last_config.as_deref() {
            Some(Object::Integer(value)) => *value,
            _ => 0,
        };
        match &*definition.borrow() {
            EnvironmentBlock::ColoredFloor(_) | EnvironmentBlock::ColoredWall(_) => Self::Color,
            EnvironmentBlock::CharacterOverlay(_) => {
                let mut field =
                    TextField::new(&CharacterOverlay::editor_value(data).to_string(), metrics);
                field.max_length = 1;
                field.set_validator(Some(Rc::new(|text| {
                    String::from_utf16(text)
                        .is_ok_and(|value| CharacterOverlay::valid_editor_input(&value))
                })));
                Self::Field(field)
            }
            EnvironmentBlock::RuneOverlay(_) => {
                let mut field = TextField::new(&data.to_string(), metrics);
                field.set_validator(Some(Rc::new(|text| {
                    String::from_utf16(text)
                        .is_ok_and(|value| RuneOverlay::valid_editor_input(&value))
                })));
                Self::Field(field)
            }
            _ => Self::Empty,
        }
    }

    pub(crate) fn apply_field(&self, world: &mut World, selected: &ContentRef) -> io::Result<()> {
        let Self::Field(field) = self else {
            unreachable!()
        };
        let text = field.text().map_err(io::Error::other)?;
        let definition = &world.environment.definitions[&selected.object_id()];
        let block = world.blocks.resolve_mut(selected);
        match &*definition.borrow() {
            EnvironmentBlock::CharacterOverlay(_) => CharacterOverlay::editor_input(block, &text),
            EnvironmentBlock::RuneOverlay(_) => RuneOverlay::editor_input(block, &text),
            _ => unreachable!(),
        }
        Ok(())
    }

    pub(crate) fn color(block: &Block) -> Color {
        // The low byte can contain border/blending flags instead of opacity.
        match block.last_config.as_deref() {
            Some(Object::Integer(color)) => rgba(*color as u32 | 0xff),
            _ => WHITE,
        }
    }
}

pub(crate) enum SelectionInput {
    Commands(Vec<TextFieldCommand>),
    Color,
    Select { block: ContentRef, right: bool },
}

enum Press {
    Color,
    Right(ContentRef),
    Grid {
        block: Option<ContentRef>,
        start: [f32; 2],
    },
    Pan,
    Knob(f32),
}

struct BlockButton {
    block: ContentRef,
    tooltip: Tooltip,
}

pub(crate) struct BlockSelection {
    filter: String,
    hud: bool,
    scale: f32,
    columns: usize,
    pointer: [f32; 2],
    search: TextField,
    last_block: Option<ContentRef>,
    config: Config,
    blocks: Vec<BlockButton>,
    rebuild: bool,
    pressed: Option<Press>,
    scroll: f32,
    name: Bounds,
    color: Bounds,
    grid: Bounds,
    icon: [f32; 2],
}

impl Default for BlockSelection {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockSelection {
    pub(super) fn new() -> Self {
        let mut search = TextField::default();
        search.max_length = 40; // Vars.maxNameLength
        Self {
            filter: String::new(),
            hud: false,
            scale: 1.0,
            columns: 6,
            pointer: [0.0; 2],
            search,
            last_block: None,
            config: Config::Empty,
            blocks: Vec::new(),
            rebuild: true,
            pressed: None,
            scroll: 0.0,
            name: Bounds::default(),
            color: Bounds::default(),
            grid: Bounds::default(),
            icon: [0.0; 2],
        }
    }

    pub(super) fn picked(&mut self) {
        self.last_block = None;
    }

    pub(crate) fn unfocus(&mut self) {
        self.search.set_focused(false);
        if let Config::Field(field) = &mut self.config {
            field.set_focused(false);
        }
    }

    fn focused(&self) -> Option<&TextField> {
        if self.search.focused() {
            Some(&self.search)
        } else if let Config::Field(field) = &self.config {
            field.focused().then_some(field)
        } else {
            None
        }
    }

    pub(crate) fn cancel_pointer(&mut self) {
        self.pressed = None;
    }

    pub(crate) fn focused_text_field_id(&self) -> Option<u64> {
        self.focused().map(TextField::instance_id)
    }

    pub(crate) fn cancel_native_repeat(&mut self, id: u64) {
        self.search.cancel_native_repeat(id);
        if let Config::Field(field) = &mut self.config {
            field.cancel_native_repeat(id);
        }
    }

    pub(crate) fn request_rebuild(&mut self) {
        self.rebuild = true;
    }

    pub(crate) fn needs_rebuild(&self) -> bool {
        self.rebuild
    }

    pub(crate) fn invalidate(&mut self) {
        self.rebuild = true;
        self.last_block = None;
        self.config = Config::Empty;
    }

    pub(crate) fn clear_filter(&mut self) {
        self.filter.clear();
        self.rebuild = true;
    }

    pub(crate) fn filter(&self) -> &str {
        &self.filter
    }

    pub(crate) fn replace_blocks(&mut self, blocks: Vec<&Block>) {
        self.blocks = blocks
            .into_iter()
            .map(|block| BlockButton {
                block: block.reference(),
                tooltip: Tooltip::new(&block.localized_name),
            })
            .collect();
        self.rebuild = false;
    }

    fn rebuild(&mut self, world: &World, assets: &impl MenuAssetSource) {
        let search = &self.filter;
        let mut blocks: Vec<_> = world
            .blocks
            .iter()
            .filter(|block| {
                block.in_editor
                    && !matches!(block.build_visibility, BuildVisibility::DebugOnly)
                    && block
                        .ui_icon
                        .as_ref()
                        .is_some_and(|region| assets.is_found(region))
                    && (search.is_empty()
                        || block
                            .localized_name
                            .to_lowercase()
                            .contains(search.as_str()))
            })
            .collect();
        blocks.sort_by_cached_key(|block| {
            let core = world
                .logistics
                .definitions
                .get(&block.object_id())
                .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)));
            (!core, block.synthetic(), block.is_overlay(), block.id)
        });
        self.replace_blocks(blocks);
    }

    fn input_field(
        &mut self,
        event: &UiInput,
        world: &mut World,
        selected: Option<&ContentRef>,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<TextFieldCommand>> {
        let search = self.search.focused();
        let response = if search {
            let response = self.search.input(event, metrics);
            if response.changed {
                self.filter = self
                    .search
                    .text()
                    .map_err(io::Error::other)?
                    .trim()
                    .split(' ')
                    .filter(|word| !word.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase();
                self.rebuild = true;
                self.scroll = 0.0;
            }
            response
        } else {
            let Config::Field(field) = &mut self.config else {
                unreachable!()
            };
            let response = field.input(event, metrics);
            // Arc Elem.newField forwards changed text to its listener only while valid.
            if response.changed && field.is_valid() {
                self.config.apply_field(world, selected.unwrap())?;
            }
            response
        };
        let mut commands = Vec::new();
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(10 | 13) => self.unfocus(),
                TextFieldCommand::Typed(_) => {}
                TextFieldCommand::TraverseFocus { .. } => {
                    self.unfocus();
                    if let Config::Field(field) = &mut self.config {
                        let next = if search { field } else { &mut self.search };
                        next.set_focused(true);
                        next.select_all();
                    } else {
                        commands.push(TextFieldCommand::OnscreenKeyboard(false));
                    }
                }
                command => commands.push(command),
            }
        }
        Ok(commands)
    }
    pub(crate) fn layout(
        &mut self,
        world: &World,
        selected: Option<&ContentRef>,
        area: Bounds,
        mobile: bool,
        s: f32,
        hud: bool,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) -> f32 {
        self.scale = s;
        self.hud = hud;
        self.columns = if mobile && !hud { 4 } else { 6 };
        let left = area.x;
        let width = area.width;
        let top = area.y + area.height;
        let center = left + width / 2.0;
        if self.last_block.as_ref() != selected {
            self.config =
                selected.map_or(Config::Empty, |block| Config::build(world, block, metrics));
            self.last_block = selected.cloned();
        }
        let style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        let search = &mut self.search;
        search.mobile = mobile;
        search.style = style.clone();
        search.scale = s;
        search.prepare(metrics);
        let icon = assets.glyph_min_size(icon_code("zoom").unwrap(), FontKind::Icon);
        let row = icon.max(search.pref_height());
        let y = top + 2.0 * s - row / 2.0;
        self.icon = [left + 6.0 * s + icon / 2.0, y];
        let x = left + icon + 14.0 * s;
        search.set_bounds(
            Bounds::new(
                x,
                y - search.pref_height() / 2.0,
                left + width - x,
                search.pref_height(),
            ),
            metrics,
        );
        let mut y = top - row + 4.0 * s;
        if !hud {
            let name = &world.resolve_block(selected.unwrap()).localized_name;
            let name_height = metrics.wrapped_height(name, FontKind::Default, s, 200.0 * s);
            let [_, _, top, bottom] = assets.drawable_padding("underline");
            let height = name_height + (top + bottom) * s;
            y -= height;
            self.name = Bounds::new(left, y, width, height);
        }
        match &mut self.config {
            Config::Empty => {}
            Config::Color => {
                y -= 64.0 * s;
                self.color = Bounds::new(center - 125.0 * s, y + 3.0 * s, 250.0 * s, 58.0 * s);
            }
            Config::Field(field) => {
                field.mobile = mobile;
                field.style = style;
                field.scale = s;
                field.prepare(metrics);
                let w = field.pref_width() * s;
                let h = field.pref_height();
                y -= h;
                field.set_bounds(Bounds::new(center - w / 2.0, y, w, h), metrics);
            }
        }
        let available = (y - area.y).max(0.0);
        let height = if hud {
            let pref = if self.blocks.is_empty() {
                10.0 * s + metrics.line_height(FontKind::Default, s)
            } else {
                self.content_height()
            };
            pref.min(available)
        } else {
            available
        };
        let width = if hud {
            6.0 * 48.0 * s
                + if self.content_height() > height {
                    12.0 * s
                } else {
                    0.0
                }
        } else {
            width
        };
        self.grid = Bounds::new(left, y - height, width, height);
        self.clamp_selection();
        self.grid.y
    }

    fn cell_size(&self) -> f32 {
        (if self.hud { 48.0 } else { 50.0 }) * self.scale
    }

    fn content_height(&self) -> f32 {
        self.blocks.len().div_ceil(self.columns) as f32 * self.cell_size()
    }

    fn scroll_max(&self) -> f32 {
        (self.content_height() - self.grid.height).max(0.0)
    }

    fn clamp_selection(&mut self) {
        self.scroll = self.scroll.clamp(0.0, self.scroll_max());
    }

    fn scroll_bar(&self) -> Option<(Bounds, Bounds)> {
        let max = self.scroll_max();
        let grid = self.grid;
        if max == 0.0 || grid.height <= 40.0 * self.scale {
            return None;
        }
        let width = 12.0 * self.scale;
        let track = Bounds::new(grid.x + grid.width - width, grid.y, width, grid.height);
        let height = (grid.height * grid.height / (grid.height + max))
            .floor()
            .max(40.0 * self.scale);
        let y = grid.y + ((grid.height - height) * (1.0 - self.scroll / max)).floor();
        Some((track, Bounds::new(track.x, y, width, height)))
    }

    fn cells(&self) -> impl Iterator<Item = (&BlockButton, Bounds)> {
        let grid = self.grid;
        let columns = self.columns;
        let cell = self.cell_size();
        let top = grid.y + grid.height + self.scroll;
        let width = grid.width - self.scroll_bar().map_or(0.0, |(track, _)| track.width);
        let left = grid.x + (width - self.blocks.len().min(columns) as f32 * cell) / 2.0;
        self.blocks
            .iter()
            .enumerate()
            .filter_map(move |(index, block)| {
                let x = left + (index % columns) as f32 * cell;
                let y = top - (index / columns + 1) as f32 * cell;
                (y < grid.y + grid.height && y + cell > grid.y)
                    .then_some((block, Bounds::new(x, y, cell, cell)))
            })
    }

    fn block_at(&self, [x, y]: [f32; 2]) -> Option<&ContentRef> {
        if !self.grid.contains(x, y) {
            return None;
        }
        self.cells()
            .find(|(_, bounds)| bounds.contains(x, y))
            .map(|(button, _)| &button.block)
    }

    pub(crate) fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        let grid = self.grid;
        self.cells()
            .map(|(button, mut bounds)| {
                let top = (bounds.y + bounds.height).min(grid.y + grid.height);
                bounds.y = bounds.y.max(grid.y);
                bounds.height = top - bounds.y;
                TooltipTarget {
                    tooltip: button.tooltip.clone(),
                    bounds,
                }
            })
            .collect()
    }

    pub(crate) fn grid_contains(&self, [x, y]: [f32; 2]) -> bool {
        self.grid.contains(x, y)
    }

    pub(crate) fn button_at(&self, point: [f32; 2]) -> bool {
        self.block_at(point).is_some()
            || (matches!(self.config, Config::Color) && self.color.contains(point[0], point[1]))
    }

    fn drag_selection(&mut self, x: f32, y: f32) {
        match self.pressed {
            Some(Press::Knob(grab)) => {
                if let Some((track, knob)) = self.scroll_bar() {
                    let fraction = 1.0 - (y - grab - track.y) / (track.height - knob.height);
                    self.scroll = fraction.clamp(0.0, 1.0) * self.scroll_max();
                }
            }
            Some(Press::Grid { start, .. })
                if (x - start[0]).abs() < 20.0 && (y - start[1]).abs() < 20.0 => {}
            Some(Press::Grid { .. } | Press::Pan) => {
                self.pressed = Some(Press::Pan);
                self.scroll += y - self.pointer[1];
                self.clamp_selection();
            }
            _ => {}
        }
    }

    pub(crate) fn input(
        &mut self,
        event: &UiInput,
        pointer: [f32; 2],
        world: &mut World,
        selected: Option<&ContentRef>,
        metrics: &impl TextMetrics,
    ) -> io::Result<Option<SelectionInput>> {
        if let UiInput::PointerMoved { x, y } = *event {
            self.drag_selection(x, y);
            self.pointer = [x, y];
            if self.focused().is_some() {
                self.input_field(event, world, selected, metrics)?;
            }
            // MapView needs the live pointer when dragging out of the table.
            return Ok(None);
        }
        self.pointer = pointer;
        let [x, y] = pointer;
        if matches!(
            event,
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown
        ) {
            self.unfocus();
        }
        match event {
            UiInput::PointerRightDown if self.hud => {
                let Some(block) = self.block_at(pointer).cloned() else {
                    return Ok(None);
                };
                self.pressed = Some(Press::Right(block));
            }
            UiInput::PointerRightUp if matches!(self.pressed, Some(Press::Right(_))) => {
                if let Some(Press::Right(block)) = self.pressed.take()
                    && self.block_at(pointer) == Some(&block)
                {
                    return Ok(Some(SelectionInput::Select { block, right: true }));
                }
            }
            UiInput::PointerDown => {
                let field = if self.search.bounds.contains(x, y) {
                    Some(&mut self.search)
                } else if let Config::Field(field) = &mut self.config {
                    field.bounds.contains(x, y).then_some(field)
                } else {
                    None
                };
                if let Some(field) = field {
                    field.input(&UiInput::PointerMoved { x, y }, metrics);
                    field.set_focused(true);
                } else if matches!(self.config, Config::Color) && self.color.contains(x, y) {
                    self.pressed = Some(Press::Color);
                } else if self.grid.contains(x, y) {
                    if let Some((track, knob)) =
                        self.scroll_bar().filter(|(track, _)| track.contains(x, y))
                    {
                        if knob.contains(x, y) {
                            self.pressed = Some(Press::Knob(y - knob.y));
                        } else {
                            self.scroll += if y < knob.y {
                                track.height
                            } else {
                                -track.height
                            };
                            self.clamp_selection();
                        }
                    } else {
                        self.pressed = Some(Press::Grid {
                            block: self.block_at(self.pointer).cloned(),
                            start: self.pointer,
                        });
                    }
                } else {
                    return Ok(None);
                }
            }
            UiInput::PointerUp if self.pressed.is_some() => match self.pressed.take().unwrap() {
                Press::Color
                    if matches!(self.config, Config::Color) && self.color.contains(x, y) =>
                {
                    return Ok(Some(SelectionInput::Color));
                }
                Press::Grid {
                    block: Some(block), ..
                } if self.block_at(pointer) == Some(&block) => {
                    return Ok(Some(SelectionInput::Select {
                        block,
                        right: false,
                    }));
                }
                _ => {}
            },
            UiInput::Scroll { amount } if self.grid.contains(x, y) => {
                self.scroll -= amount * self.grid.height * 0.9 / 4.0;
                self.clamp_selection();
                return Ok(Some(SelectionInput::Commands(Vec::new())));
            }
            UiInput::Scroll { .. } => return Ok(None),
            UiInput::KeyEscape if self.focused().is_some() => {
                self.unfocus();
                return Ok(Some(SelectionInput::Commands(Vec::new())));
            }
            _ if self.focused().is_none() => return Ok(None),
            _ => {}
        }
        let commands = if self.focused().is_some() {
            self.input_field(event, world, selected, metrics)?
        } else {
            Vec::new()
        };
        Ok(Some(SelectionInput::Commands(commands)))
    }

    pub(crate) fn draw(
        &mut self,
        list: &mut DrawList,
        world: &World,
        selected: Option<&ContentRef>,
        pointer: [f32; 2],
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        mut overlay: impl FnMut(&mut DrawList, &Block, Bounds),
    ) {
        let s = self.scale;
        list.color = WHITE;
        icon_draw::centered(list, icon_code("zoom").unwrap(), self.icon);
        self.search.message_text = Some(bundle.resolve("@players.search").into());
        self.search.draw(list, metrics, 1.0);
        if !self.hud {
            let selected = world.resolve_block(selected.unwrap());
            let name = self.name;
            list.color = WHITE;
            list.nine_patch("underline", name.rect(), s);
            let [_, _, top, bottom] = assets.drawable_padding("underline");
            list.text_wrapped(
                &selected.localized_name,
                [
                    name.x + name.width / 2.0,
                    name.y + (name.height + (bottom - top) * s) / 2.0,
                ],
                200.0 * s,
                s,
                align::CENTER,
                FontKind::Default,
            );
        }
        let [x, y] = pointer;
        match &mut self.config {
            Config::Empty => {}
            Config::Field(field) => field.draw(list, metrics, 1.0),
            Config::Color => {
                let b = self.color;
                let state = if matches!(self.pressed, Some(Press::Color)) {
                    "down"
                } else if b.contains(x, y) {
                    "over"
                } else {
                    "up"
                };
                styles
                    .get("cleart")
                    .drawable(state)
                    .unwrap()
                    .draw(list, b, s, 1.0);
                list.color = WHITE;
                list.nine_patch(
                    "pane",
                    [b.x + 4.0 * s, b.y + 4.0 * s, 50.0 * s, 50.0 * s],
                    s,
                );
                list.color = Config::color(world.resolve_block(selected.unwrap()));
                list.rect(b.x + 8.0 * s, b.y + 8.0 * s, 42.0 * s, 42.0 * s);
                list.color = WHITE;
                list.text(
                    bundle.resolve("@color"),
                    [b.x + 64.0 * s, b.y + b.height / 2.0],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
        }
        let grid = self.grid;
        list.push_clip(grid.rect());
        if self.blocks.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@none.found"),
                [grid.x + 54.0 * s, grid.y + grid.height - 10.0 * s],
                s,
                0.0,
                align::TOP | align::LEFT,
                FontKind::Default,
            );
        }
        for (button, b) in self.cells() {
            let reference = &button.block;
            let state = if matches!(&self.pressed, Some(Press::Grid { block: Some(block), .. }) if block == reference)
            {
                "down"
            } else if Some(reference) == selected {
                "checked"
            } else if grid.contains(x, y) && b.contains(x, y) {
                "over"
            } else {
                "up"
            };
            styles
                .get("clearNoneTogglei")
                .drawable(state)
                .unwrap()
                .draw(list, b, s, 1.0);
            let block = world.resolve_block(reference);
            let icon = block.ui_icon.as_ref().unwrap();
            let fit = 32.0 * s / icon.width.max(icon.height);
            list.color = WHITE;
            list.sprite(
                &icon.name,
                b.x + b.width / 2.0,
                b.y + b.height / 2.0,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
            overlay(list, block, b);
        }
        list.pop_clip();
        if let Some((track, knob)) = self.scroll_bar() {
            let style = styles.get("smallPane");
            style.drawable("vScroll").unwrap().draw(list, track, s, 1.0);
            style
                .drawable("vScrollKnob")
                .unwrap()
                .draw(list, knob, s, 1.0);
        }
    }
}

impl MapEditorDialog {
    pub fn selection_active(&self) -> bool {
        self.shown
            && !self.menu_shown
            && !self.confirming_exit
            && !self.color_picker.shown
            && !self.generate.shown
            && !self.info.shown
            && !self.info_rules.shown
            && !self.info_generate.shown
            && !self.assets.shown
            && !self.objectives.shown
            && !self.map_load.shown
            && !self.map_load.chooser_shown
            && !self.resize_dialog.shown
            && !self.processors.shown
            && !self.sector_generate.shown
            && !self.locales.active()
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.selection_active() {
            return None;
        }
        self.selection.focused_text_field_id()
    }

    pub fn has_keyboard_focus(&self) -> bool {
        self.focused_text_field_id().is_some()
    }

    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.selection.cancel_native_repeat(id);
    }

    pub fn rebuild_block_selection(&mut self) {
        self.selection.invalidate();
        self.renderer = super::EditorRenderer::default();
    }

    pub fn block_tooltip_targets(&self) -> Vec<TooltipTarget> {
        self.selection.tooltip_targets()
    }

    pub fn selection_button_at(&self, point: [f32; 2]) -> bool {
        self.selection.button_at(point)
    }

    #[cfg(test)]
    fn cells(&self) -> impl Iterator<Item = (&BlockButton, Bounds)> {
        self.selection.cells()
    }

    #[cfg(test)]
    fn scroll_max(&self) -> f32 {
        self.selection.scroll_max()
    }

    fn columns(&self) -> usize {
        if self.mobile { 4 } else { 6 }
    }

    pub(super) fn selection_width(&self) -> f32 {
        // Six 50px cells and the smallPane knob; the color cell needs 250 + 2 * 3.
        (self.columns() as f32 * 50.0 + 12.0).max(256.0) * self.scale
    }

    fn layout_selection(
        &mut self,
        world: &World,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let s = self.scale;
        let width = self.selection_width();
        let left = self.width - width;
        if self.selection.rebuild {
            self.selection.rebuild(world, assets);
        }
        let bottom = 128.0 * s;
        self.selection.layout(
            world,
            Some(&self.editor.draw_block),
            Bounds::new(left, bottom, width, self.height - bottom),
            self.mobile,
            s,
            false,
            styles,
            metrics,
            assets,
        );
    }

    /// The scene routes the right-hand table before borrowing the simulation for MapView.
    pub(crate) fn input_selection(
        &mut self,
        event: &UiInput,
        world: &mut World,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) -> io::Result<Option<Vec<TextFieldCommand>>> {
        if !self.selection_active() {
            return Ok(None);
        }
        if matches!(
            event,
            UiInput::PointerDown | UiInput::PointerUp | UiInput::Scroll { .. }
        ) {
            self.layout_selection(world, styles, metrics, assets);
        }
        match self.selection.input(
            event,
            self.pointer,
            world,
            Some(&self.editor.draw_block),
            metrics,
        )? {
            Some(SelectionInput::Color) => {
                let block = self.editor.draw_block.clone();
                self.color_picker
                    .show(Config::color(world.resolve_block(&block)), false);
                self.color_block = Some(block);
            }
            Some(SelectionInput::Select { block, .. }) => {
                self.editor.draw_block = block;
                self.layout_selection(world, styles, metrics, assets);
            }
            Some(SelectionInput::Commands(commands)) => return Ok(Some(commands)),
            None => return Ok(None),
        }
        Ok(Some(Vec::new()))
    }

    pub(super) fn input_color_picker(&mut self, event: UiInput, world: &mut World) {
        let color = self.color_picker.input(event);
        if !self.color_picker.shown {
            let block = self.color_block.take().unwrap();
            if let Some(color) = color {
                world.resolve_block_mut(&block).last_config =
                    Some(Rc::new(Object::Integer(color.rgba() as i32)));
            }
        }
    }

    pub(super) fn draw_selection(
        &mut self,
        list: &mut DrawList,
        world: &World,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        self.layout_selection(world, styles, metrics, assets);
        self.selection.draw(
            list,
            world,
            Some(&self.editor.draw_block),
            self.pointer,
            bundle,
            styles,
            metrics,
            assets,
            |_, _, _| {},
        );
    }
}
