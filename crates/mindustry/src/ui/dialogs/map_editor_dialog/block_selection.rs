// Source: core/src/mindustry/editor/MapEditorDialog.java (addBlockSelection, rebuildBlockSelection)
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

enum Config {
    Empty,
    Color,
    Field(TextField),
}

impl Config {
    fn build(world: &World, selected: &ContentRef, metrics: &impl TextMetrics) -> Self {
        if !world.resolve_block(selected).editor_configurable {
            return Self::Empty;
        }
        let Some(definition) = world.environment.definitions.get(&selected.object_id()) else {
            return Self::Empty;
        };
        match &*definition.borrow() {
            EnvironmentBlock::ColoredFloor(_) | EnvironmentBlock::ColoredWall(_) => Self::Color,
            EnvironmentBlock::CharacterOverlay(overlay) => {
                let mut field = TextField::new(&overlay.editor_value().to_string(), metrics);
                field.max_length = 1;
                field.set_validator(Some(Rc::new(|text| {
                    String::from_utf16(text)
                        .is_ok_and(|value| CharacterOverlay::valid_editor_input(&value))
                })));
                Self::Field(field)
            }
            EnvironmentBlock::RuneOverlay(overlay) => {
                let mut field =
                    TextField::new(&overlay.last_config.unwrap_or(0).to_string(), metrics);
                field.set_validator(Some(Rc::new(|text| {
                    String::from_utf16(text)
                        .is_ok_and(|value| RuneOverlay::valid_editor_input(&value))
                })));
                Self::Field(field)
            }
            _ => Self::Empty,
        }
    }

    fn color(block: &Block) -> Color {
        // The low byte can contain border/blending flags instead of opacity.
        match block.last_config.as_deref() {
            Some(Object::Integer(color)) => rgba(*color as u32 | 0xff),
            _ => WHITE,
        }
    }
}

enum Press {
    Color,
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

pub(super) struct BlockSelection {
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

impl BlockSelection {
    pub(super) fn new() -> Self {
        let mut search = TextField::default();
        search.max_length = 40; // Vars.maxNameLength
        Self {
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

    pub(super) fn unfocus(&mut self) {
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

    fn rebuild(&mut self, world: &World, assets: &impl MenuAssetSource) {
        let search = self.search.text().unwrap();
        let search = search
            .trim()
            .split(' ')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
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
                    && (search.is_empty() || block.localized_name.to_lowercase().contains(&search))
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
        self.blocks = blocks
            .into_iter()
            .map(|block| BlockButton {
                block: block.reference(),
                tooltip: Tooltip::new(&block.localized_name),
            })
            .collect();
        self.rebuild = false;
    }

    fn input_field(
        &mut self,
        event: &UiInput,
        world: &World,
        selected: &ContentRef,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<TextFieldCommand>> {
        let search = self.search.focused();
        let response = if search {
            let response = self.search.input(event, metrics);
            if response.changed {
                self.rebuild = true;
                self.scroll = 0.0;
            }
            response
        } else {
            let Config::Field(field) = &mut self.config else {
                unreachable!()
            };
            let response = field.input(event, metrics);
            if response.changed {
                // Arc's validator selects the background; the ChangeListener still fires.
                let text = field.text().map_err(io::Error::other)?;
                let definition = &world.environment.definitions[&selected.object_id()];
                match &mut *definition.borrow_mut() {
                    EnvironmentBlock::CharacterOverlay(overlay) => overlay.editor_input(&text),
                    EnvironmentBlock::RuneOverlay(overlay) => overlay.editor_input(&text),
                    _ => unreachable!(),
                }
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
}

impl MapEditorDialog {
    pub fn selection_active(&self) -> bool {
        self.shown
            && !self.menu_shown
            && !self.color_picker.shown
            && !self.generate.shown
            && !self.info.shown
            && !self.info_rules.shown
            && !self.info_generate.shown
            && !self.assets.shown
            && !self.objectives.shown
            && !self.map_load.shown
            && !self.map_load.import_shown
            && !self.resize_dialog.shown
            && !self.processors.shown
            && !self.sector_generate.shown
            && !self.locales.active()
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.selection_active() {
            return None;
        }
        self.selection.focused().map(TextField::instance_id)
    }

    pub fn has_keyboard_focus(&self) -> bool {
        self.focused_text_field_id().is_some()
    }

    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.selection.search.cancel_native_repeat(id);
        if let Config::Field(field) = &mut self.selection.config {
            field.cancel_native_repeat(id);
        }
    }

    pub fn rebuild_block_selection(&mut self) {
        self.selection.rebuild = true;
        self.selection.last_block = None;
        self.renderer = super::EditorRenderer::default();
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
        let center = left + width / 2.0;
        let selected = &self.editor.draw_block;
        let panel = &mut self.selection;
        if panel.rebuild {
            panel.rebuild(world, assets);
        }
        if panel.last_block.as_ref() != Some(selected) {
            panel.config = Config::build(world, selected, metrics);
            panel.last_block = Some(selected.clone());
        }
        let style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        let search = &mut panel.search;
        search.mobile = self.mobile;
        search.style = style.clone();
        search.scale = s;
        search.prepare(metrics);
        let icon = assets.glyph_min_size(icon_code("zoom").unwrap(), FontKind::Icon);
        let row = icon.max(search.pref_height());
        let y = self.height + 2.0 * s - row / 2.0;
        panel.icon = [left + 6.0 * s + icon / 2.0, y];
        let x = left + icon + 14.0 * s;
        search.set_bounds(
            Bounds::new(
                x,
                y - search.pref_height() / 2.0,
                self.width - x,
                search.pref_height(),
            ),
            metrics,
        );
        let name = &world.resolve_block(selected).localized_name;
        let name_height = metrics.wrapped_height(name, FontKind::Default, s, 200.0 * s);
        let [_, _, top, bottom] = assets.drawable_padding("underline");
        let height = name_height + (top + bottom) * s;
        let mut y = self.height - row + 4.0 * s - height;
        panel.name = Bounds::new(left, y, width, height);
        match &mut panel.config {
            Config::Empty => {}
            Config::Color => {
                y -= 64.0 * s;
                panel.color = Bounds::new(center - 125.0 * s, y + 3.0 * s, 250.0 * s, 58.0 * s);
            }
            Config::Field(field) => {
                field.mobile = self.mobile;
                field.style = style;
                field.scale = s;
                field.prepare(metrics);
                let w = field.pref_width() * s;
                let h = field.pref_height();
                y -= h;
                field.set_bounds(Bounds::new(center - w / 2.0, y, w, h), metrics);
            }
        }
        let bottom = 128.0 * s;
        panel.grid = Bounds::new(left, bottom, width, (y - bottom).max(0.0));
        self.clamp_selection();
    }

    fn scroll_max(&self) -> f32 {
        let height =
            self.selection.blocks.len().div_ceil(self.columns()) as f32 * 50.0 * self.scale;
        (height - self.selection.grid.height).max(0.0)
    }

    fn clamp_selection(&mut self) {
        self.selection.scroll = self.selection.scroll.clamp(0.0, self.scroll_max());
    }

    fn scroll_bar(&self) -> Option<(Bounds, Bounds)> {
        let max = self.scroll_max();
        let grid = self.selection.grid;
        if max == 0.0 || grid.height <= 40.0 * self.scale {
            return None;
        }
        let width = 12.0 * self.scale;
        let track = Bounds::new(self.width - width, grid.y, width, grid.height);
        let height = (grid.height * grid.height / (grid.height + max))
            .floor()
            .max(40.0 * self.scale);
        let y = grid.y + ((grid.height - height) * (1.0 - self.selection.scroll / max)).floor();
        Some((track, Bounds::new(track.x, y, width, height)))
    }

    fn cells(&self) -> impl Iterator<Item = (&BlockButton, Bounds)> {
        let grid = self.selection.grid;
        let columns = self.columns();
        let cell = 50.0 * self.scale;
        let top = grid.y + grid.height + self.selection.scroll;
        let width = grid.width - self.scroll_bar().map_or(0.0, |(track, _)| track.width);
        let left = grid.x + (width - self.selection.blocks.len().min(columns) as f32 * cell) / 2.0;
        self.selection
            .blocks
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
        if !self.selection.grid.contains(x, y) {
            return None;
        }
        self.cells()
            .find(|(_, bounds)| bounds.contains(x, y))
            .map(|(button, _)| &button.block)
    }

    pub fn block_tooltip_targets(&self) -> Vec<TooltipTarget> {
        let grid = self.selection.grid;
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

    pub fn selection_button_at(&self, point: [f32; 2]) -> bool {
        self.block_at(point).is_some()
            || (matches!(self.selection.config, Config::Color)
                && self.selection.color.contains(point[0], point[1]))
    }

    fn drag_selection(&mut self, x: f32, y: f32) {
        match self.selection.pressed {
            Some(Press::Knob(grab)) => {
                if let Some((track, knob)) = self.scroll_bar() {
                    let fraction = 1.0 - (y - grab - track.y) / (track.height - knob.height);
                    self.selection.scroll = fraction.clamp(0.0, 1.0) * self.scroll_max();
                }
            }
            Some(Press::Grid { start, .. })
                if (x - start[0]).abs() < 20.0 && (y - start[1]).abs() < 20.0 => {}
            Some(Press::Grid { .. } | Press::Pan) => {
                self.selection.pressed = Some(Press::Pan);
                self.selection.scroll += y - self.pointer[1];
                self.clamp_selection();
            }
            _ => {}
        }
    }

    /// The scene routes the right-hand table before borrowing the simulation for MapView.
    pub(crate) fn input_selection(
        &mut self,
        event: &UiInput,
        world: &World,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) -> io::Result<Option<Vec<TextFieldCommand>>> {
        if !self.selection_active() {
            return Ok(None);
        }
        if let UiInput::PointerMoved { x, y } = *event {
            self.drag_selection(x, y);
            if self.selection.focused().is_some() {
                self.selection
                    .input_field(event, world, &self.editor.draw_block, metrics)?;
            }
            // MapView also needs the live pointer, including when dragging out of the table.
            return Ok(None);
        }
        let [x, y] = self.pointer;
        if matches!(event, UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown) {
            self.selection.unfocus();
        }
        if !matches!(
            event,
            UiInput::PointerDown | UiInput::PointerUp | UiInput::Scroll { .. }
        ) && self.selection.focused().is_none()
        {
            return Ok(None);
        }
        self.layout_selection(world, styles, metrics, assets);
        let panel = &mut self.selection;
        match event {
            UiInput::PointerDown => {
                let field = if panel.search.bounds.contains(x, y) {
                    Some(&mut panel.search)
                } else if let Config::Field(field) = &mut panel.config {
                    field.bounds.contains(x, y).then_some(field)
                } else {
                    None
                };
                if let Some(field) = field {
                    field.input(&UiInput::PointerMoved { x, y }, metrics);
                    field.set_focused(true);
                } else if matches!(panel.config, Config::Color) && panel.color.contains(x, y) {
                    panel.pressed = Some(Press::Color);
                } else if panel.grid.contains(x, y) {
                    if let Some((track, knob)) =
                        self.scroll_bar().filter(|(track, _)| track.contains(x, y))
                    {
                        if knob.contains(x, y) {
                            self.selection.pressed = Some(Press::Knob(y - knob.y));
                        } else {
                            self.selection.scroll += if y < knob.y {
                                track.height
                            } else {
                                -track.height
                            };
                            self.clamp_selection();
                        }
                    } else {
                        self.selection.pressed = Some(Press::Grid {
                            block: self.block_at(self.pointer).cloned(),
                            start: self.pointer,
                        });
                    }
                } else {
                    return Ok(None);
                }
            }
            UiInput::PointerUp if panel.pressed.is_some() => match panel.pressed.take().unwrap() {
                Press::Color
                    if matches!(panel.config, Config::Color) && panel.color.contains(x, y) =>
                {
                    let block = self.editor.draw_block.clone();
                    self.color_picker
                        .show(Config::color(world.resolve_block(&block)), false);
                    self.color_block = Some(block);
                }
                Press::Grid {
                    block: Some(block), ..
                } if self.block_at(self.pointer) == Some(&block) => {
                    self.editor.draw_block = block;
                    self.layout_selection(world, styles, metrics, assets);
                }
                _ => {}
            },
            UiInput::Scroll { amount } if panel.grid.contains(x, y) => {
                panel.scroll -= amount * panel.grid.height * 0.9 / 4.0;
                self.clamp_selection();
                return Ok(Some(Vec::new()));
            }
            UiInput::Scroll { .. } => return Ok(None),
            UiInput::KeyEscape => {
                panel.unfocus();
                return Ok(Some(Vec::new()));
            }
            _ if panel.focused().is_none() => return Ok(None),
            _ => {}
        }
        if self.selection.focused().is_some() {
            let commands =
                self.selection
                    .input_field(event, world, &self.editor.draw_block, metrics)?;
            return Ok(Some(commands));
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
        let s = self.scale;
        let selected = world.resolve_block(&self.editor.draw_block);
        let panel = &mut self.selection;
        list.color = WHITE;
        icon_draw::centered(list, icon_code("zoom").unwrap(), panel.icon);
        panel.search.message_text = Some(bundle.resolve("@players.search").into());
        panel.search.draw(list, metrics, 1.0);
        let name = panel.name;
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
        let [x, y] = self.pointer;
        match &mut panel.config {
            Config::Empty => {}
            Config::Field(field) => field.draw(list, metrics, 1.0),
            Config::Color => {
                let b = panel.color;
                let state = if matches!(panel.pressed, Some(Press::Color)) {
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
                list.color = Config::color(selected);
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
        let grid = panel.grid;
        list.push_clip(grid.rect());
        if panel.blocks.is_empty() {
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
            let state = if matches!(&self.selection.pressed, Some(Press::Grid { block: Some(block), .. }) if block == reference)
            {
                "down"
            } else if reference == &self.editor.draw_block {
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
            let icon = world.resolve_block(reference).ui_icon.as_ref().unwrap();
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
