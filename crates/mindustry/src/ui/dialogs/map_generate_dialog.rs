// Source: core/src/mindustry/editor/MapGenerateDialog.java
use crate::{
    arc::math::Vec2,
    arc::scene::ui::tooltip::{Tooltip, TooltipTarget},
    content::{Blocks, ContentRegistry},
    core::World,
    ctype::ContentRef,
    graphics::draw::{DrawList, FontKind, align},
    maps::filters::{
        BlockOption, Filter, FilterContentView, FilterKind, FilterOption, GenerateInput, MirrorFilter,
        PackTile,
    },
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE, rgba},
        fonts::icon_code,
    },
    world::{BlockStore, Tiles},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GenerateCommand {
    Apply,
    Store,
    Copy,
    Paste,
    Reset,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditHit {
    Back,
    Copy,
    Paste,
    Clear,
    Reset,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Hit {
    Back,
    Apply,
    Randomize,
    Edit,
    Add,
    Card,
    Code(usize),
    Reseed(usize),
    Duplicate(usize),
    DefaultOres,
    Remove(usize),
    Up(usize),
    Down(usize),
    Type(usize),
    Option(usize, usize),
    Block(ContentRef),
}

pub struct MapGenerateDialog {
    pub shown: bool,
    pub applied: bool,
    pub filters: Vec<Filter>,
    pub selected: Option<usize>,
    pub clipboard_available: bool,
    edit_shown: bool,
    edit_pressed: Option<EditHit>,
    edit_scroll: f32,
    preview: Option<Tiles>,
    adding: bool,
    picker: Option<(usize, BlockOption)>,
    slider: Option<(usize, Bounds)>,
    block_press: Option<(usize, usize, bool)>,
    editing_logic: Option<usize>,
    tips: Vec<(Hit, Tooltip)>,
    dragging_mirror: Option<usize>,
    pressed: Option<Hit>,
    pointer: [f32; 2],
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    selection_scroll: f32,
}
impl Default for MapGenerateDialog {
    fn default() -> Self {
        Self::new(true)
    }
}
impl MapGenerateDialog {
    pub fn new(applied: bool) -> Self {
        Self {
            shown: false,
            applied,
            filters: Vec::new(),
            selected: None,
            clipboard_available: false,
            edit_shown: false,
            edit_pressed: None,
            edit_scroll: 0.0,
            preview: None,
            adding: false,
            picker: None,
            slider: None,
            block_press: None,
            editing_logic: None,
            tips: Vec::new(),
            dragging_mirror: None,
            pressed: None,
            pointer: [0.0; 2],
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
            selection_scroll: 0.0,
        }
    }
    pub fn show(&mut self, world: &World, pointer: [f32; 2]) {
        self.shown = true;
        self.pointer = pointer;
        self.scroll = 0.0;
        self.selection_scroll = 0.0;
        self.pressed = None;
        self.dragging_mirror = None;
        self.slider = None;
        self.block_press = None;
        self.editing_logic = None;
        self.tips.clear();
        self.edit_shown = false;
        self.edit_pressed = None;
        self.edit_scroll = 0.0;
        self.adding = false;
        self.picker = None;
        self.update_preview(world);
    }
    pub fn finish_apply(&mut self) {
        self.preview = None;
        self.shown = false;
    }
    fn back(&mut self, commands: &mut Vec<GenerateCommand>) {
        self.pressed = None;
        self.slider = None;
        self.dragging_mirror = None;
        self.block_press = None;
        if self.adding || self.picker.is_some() {
            self.adding = false;
            self.picker = None;
        } else if self.applied {
            // The applied dialog keeps its filter list for the next show().
            self.finish_apply();
        } else {
            commands.push(GenerateCommand::Store);
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.clamp_filter_scroll();
        self.edit_scroll = self
            .edit_scroll
            .clamp(0.0, (self.edit_panel().height - self.edit_pane().height).max(0.0));
    }
    pub fn copy_text(&self, registry: &ContentRegistry, blocks: &BlockStore) -> Result<String, String> {
        crate::maps::maps::write_filters(&self.filters, registry, blocks)
    }
    pub fn logic_code(&self) -> Option<&str> {
        let FilterKind::Logic(logic) = &self.filters[self.editing_logic?].kind else {
            unreachable!()
        };
        Some(logic.code.as_deref().unwrap_or(""))
    }
    pub fn finish_logic(&mut self, code: Option<String>) {
        let index = self.editing_logic.take().unwrap();
        if let Some(code) = code {
            let FilterKind::Logic(logic) = &mut self.filters[index].kind else {
                unreachable!()
            };
            logic.code = Some(code);
        }
    }
    pub fn paste_text(
        &mut self,
        text: &str,
        registry: &ContentRegistry,
        world: &World,
    ) -> Result<(), String> {
        let values: Vec<serde_json::Value> = serde_json::from_str(text).map_err(|error| error.to_string())?;
        self.filters = values
            .iter()
            .map(|value| Filter::from_json(value, registry))
            .collect::<Result<_, _>>()?;
        self.selected = None;
        self.update_preview(world);
        Ok(())
    }
    pub fn update_preview(&mut self, world: &World) {
        self.clamp_filter_scroll();
        // MapGenerateDialog.update packs only the three block IDs. The real
        // editor writeback has its own data buffer and synthetic-block policy.
        if self.filters.is_empty() {
            self.preview = None;
            return;
        }
        let mut tiles = Tiles::new(world.width(), world.height(), world.block_ref(Blocks::AIR));
        for (source, target) in world.tiles.iter().zip(tiles.iter_mut()) {
            target.block = world.block_ref(source.block.id());
            target.floor = world.block_ref(source.floor.id());
            target.overlay = world.block_ref(source.overlay.id());
        }
        let content = FilterContentView {
            blocks: &world.blocks,
            environment: &world.environment,
            air: world.block_ref(Blocks::AIR),
            spawn: world.block_ref(Blocks::SPAWN),
        };
        for mut filter in self.filters.iter().cloned() {
            let mut output = Vec::with_capacity(tiles.array.len());
            for tile in &tiles {
                let mut input = GenerateInput::from_tile(tile, tiles.width, tiles.height);
                filter.apply_tile(&mut input, &tiles, &content);
                output.push(PackTile::get(
                    input.block.id(),
                    input.floor.id(),
                    input.overlay.id(),
                ));
            }
            for (tile, packed) in tiles.iter_mut().zip(output) {
                tile.block = world.block_ref(PackTile::block(packed));
                tile.floor = world.block_ref(PackTile::floor(packed));
                tile.overlay = world.block_ref(PackTile::overlay(packed));
            }
        }
        self.preview = Some(tiles);
    }
    fn columns(&self) -> usize {
        ((self.width * 0.5 / (290.0 * self.scale)) as usize).max(1)
    }
    fn filter_pane(&self) -> Bounds {
        let s = self.scale;
        let width = ((self.width - 26.0 * s) * 0.5).max((self.columns() as f32 * 286.0 + 6.0) * s);
        Bounds::new(
            self.width - 8.0 * s - width,
            80.0 * s,
            width,
            self.height - 144.0 * s,
        )
    }
    fn preview_area(&self) -> Bounds {
        let pane = self.filter_pane();
        let s = self.scale;
        Bounds::new(8.0 * s, pane.y, pane.x - 18.0 * s, pane.height)
    }
    fn preview_bounds(&self, tiles: &Tiles) -> Bounds {
        let available = self.preview_area();
        let unit = (available.width / tiles.width as f32).min(available.height / tiles.height as f32);
        Bounds::new(
            available.x + (available.width - tiles.width as f32 * unit) / 2.0,
            available.y + (available.height - tiles.height as f32 * unit) / 2.0,
            tiles.width as f32 * unit,
            tiles.height as f32 * unit,
        )
    }
    fn hit_mirror(&self) -> Option<usize> {
        if self.adding || self.picker.is_some() {
            return None;
        }
        let bounds = self.preview_bounds(self.preview.as_ref()?);
        // The original listener belongs to the preview image, not its extended axes.
        if !self.preview_area().contains(self.pointer[0], self.pointer[1]) {
            return None;
        }
        let mut best = None;
        let mut distance = f32::MAX;
        let mut count = 0;
        for (index, filter) in self.filters.iter().enumerate() {
            let FilterKind::Mirror(mirror) = &filter.kind else {
                continue;
            };
            let px = bounds.x + mirror.axis_x.clamp(0.0, 1.0) * bounds.width;
            let py = bounds.y + mirror.axis_y.clamp(0.0, 1.0) * bounds.height;
            let mut direction = Vec2::ZERO;
            direction.trns_exact(mirror.angle as f32 - 90.0, 1.0);
            let next = ((self.pointer[0] - px) * direction.y - (self.pointer[1] - py) * direction.x).abs();
            if next < distance {
                best = Some(index);
                distance = next;
            }
            count += 1;
        }
        let pad = 16.0 * self.scale;
        if distance <= pad
            || (count == 1
                && Bounds::new(
                    bounds.x - pad,
                    bounds.y - pad,
                    bounds.width + pad * 2.0,
                    bounds.height + pad * 2.0,
                )
                .contains(self.pointer[0], self.pointer[1]))
        {
            best
        } else {
            None
        }
    }
    fn drag_mirror(&mut self, index: usize, world: &World) {
        let bounds = self.preview_bounds(self.preview.as_ref().unwrap());
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let FilterKind::Mirror(mirror) = &mut self.filters[index].kind else {
            unreachable!()
        };
        mirror.axis_x = ((self.pointer[0] - bounds.x) / bounds.width).clamp(0.0, 1.0);
        mirror.axis_y = ((self.pointer[1] - bounds.y) / bounds.height).clamp(0.0, 1.0);
        self.update_preview(world);
    }
    fn types(&self) -> Vec<&'static str> {
        Filter::ALL_TYPES
            .into_iter()
            .filter(|class| !self.applied || !Filter::is_post_type(class))
            .collect()
    }
    fn option_height(option: &FilterOption) -> f32 {
        match option {
            FilterOption::Slider { .. } => 48.0,
            FilterOption::Block { .. } => 56.0,
            FilterOption::Toggle { .. } => 46.0,
        }
    }
    fn row_height(&self, row: &[Filter]) -> f32 {
        let tallest = row
            .iter()
            .map(|filter| {
                let code = if matches!(filter.kind, FilterKind::Logic(_)) {
                    56.0
                } else {
                    0.0
                };
                code + filter.options().iter().map(Self::option_height).sum::<f32>()
            })
            .fold(0.0, f32::max);
        (6.0 + 42.0 + 12.0 + tallest) * self.scale
    }
    fn clamp_filter_scroll(&mut self) {
        let height: f32 = self
            .filters
            .chunks(self.columns())
            .map(|row| self.row_height(row))
            .sum();
        self.scroll = self
            .scroll
            .clamp(0.0, (height - self.filter_pane().height).max(0.0));
    }

    fn scroll_filters(&mut self, world: &World, amount: f32) {
        let pane = self.content_pane();
        if !pane.contains(self.pointer[0], self.pointer[1]) {
            return;
        }
        let delta = amount * pane.height * 0.9 / 4.0;
        let content_height = if self.adding {
            (self.types().len() + 1).div_ceil(3) as f32 * 56.0 * self.scale
        } else if let Some((_, selection)) = self.picker {
            let air = world.block_ref(Blocks::AIR);
            world
                .blocks
                .iter()
                .filter(|block| selection.accepts(block, &air))
                .count()
                .div_ceil(10) as f32
                * 38.0
                * self.scale
        } else {
            self.scroll += delta;
            self.clamp_filter_scroll();
            return;
        };
        self.selection_scroll =
            (self.selection_scroll + delta).clamp(0.0, (content_height - pane.height).max(0.0));
    }

    fn move_filter(&mut self, from: usize, to: usize, world: &World) {
        self.filters.swap(from, to);
        self.selected = self.selected.map(|index| {
            if index == from {
                to
            } else if index == to {
                from
            } else {
                index
            }
        });
        self.update_preview(world);
    }

    fn content_pane(&self) -> Bounds {
        if !self.adding && self.picker.is_none() {
            return self.filter_pane();
        }
        let width = (if self.adding { 585.0 } else { 380.0 }) * self.scale;
        Bounds::new(
            (self.width - width) / 2.0,
            90.0 * self.scale,
            width,
            self.height - 180.0 * self.scale,
        )
    }

    fn filter_controls(&self, out: &mut Vec<(Hit, Bounds, String)>) {
        let s = self.scale;
        let pane = self.filter_pane();
        let columns = self.columns();
        let mut top = pane.y + pane.height + self.scroll;
        for (row_index, row) in self.filters.chunks(columns).enumerate() {
            let height = self.row_height(row);
            top -= height;
            if top >= pane.y + pane.height || top + height <= pane.y {
                continue;
            }
            for (col, filter) in row.iter().enumerate() {
                let index = row_index * columns + col;
                let x = pane.x + (3.0 + col as f32 * 286.0) * s;
                let header_y = top + height - 45.0 * s;
                out.push((
                    Hit::Card,
                    Bounds::new(x, top + 3.0 * s, 280.0 * s, height - 6.0 * s),
                    format!("@filter.{}", filter.class_tag().to_lowercase()),
                ));
                let mut right = x + 280.0 * s;
                for (hit, visible) in [
                    (Hit::Remove(index), true),
                    (Hit::Duplicate(index), true),
                    (Hit::Down(index), index + 1 < self.filters.len()),
                    (Hit::Up(index), index > 0),
                    (Hit::Reseed(index), true),
                ] {
                    if visible {
                        right -= 36.0 * s;
                        out.push((
                            hit,
                            Bounds::new(right, header_y, 36.0 * s, 42.0 * s),
                            String::new(),
                        ));
                    }
                }
                let mut y = header_y - 6.0 * s;
                if matches!(filter.kind, FilterKind::Logic(_)) {
                    y -= 56.0 * s;
                    out.push((
                        Hit::Code(index),
                        Bounds::new(x + 10.0 * s, y + 4.0 * s, 48.0 * s, 48.0 * s),
                        "@filter.option.code".into(),
                    ));
                }
                for (option_index, option) in filter.options().iter().enumerate() {
                    y -= Self::option_height(option) * s;
                    let bounds = match option {
                        FilterOption::Slider { .. } => {
                            Bounds::new(x + 9.0 * s, y + 3.0 * s, 262.0 * s, 42.0 * s)
                        }
                        FilterOption::Block { .. } => {
                            Bounds::new(x + 10.0 * s, y + 4.0 * s, 48.0 * s, 48.0 * s)
                        }
                        FilterOption::Toggle { .. } => {
                            Bounds::new(x + 6.0 * s, y + 5.0 * s, 268.0 * s, 36.0 * s)
                        }
                    };
                    out.push((
                        Hit::Option(index, option_index),
                        bounds,
                        format!("@filter.option.{}", option.name()),
                    ));
                }
            }
        }
    }

    fn controls(&self, world: &World) -> Vec<(Hit, Bounds, String)> {
        let s = self.scale;
        let mut out = Vec::new();
        let labels = [
            (Hit::Back, "@back"),
            (Hit::Apply, "@editor.apply"),
            (Hit::Randomize, "@editor.randomize"),
            (Hit::Edit, "@edit"),
            (Hit::Add, "@add"),
        ];
        if self.adding || self.picker.is_some() {
            // Both selections are modal BaseDialogs with their own close button.
            out.push((
                Hit::Back,
                Bounds::new((self.width - 210.0 * s) / 2.0, 8.0 * s, 210.0 * s, 64.0 * s),
                "@back".into(),
            ));
        } else {
            let count = if self.applied { 5 } else { 4 };
            let size = (184.0 * s).min(self.width / count as f32);
            let mut index = 0;
            for (hit, text) in labels {
                if hit == Hit::Apply && !self.applied {
                    continue;
                }
                out.push((
                    hit,
                    Bounds::new(
                        self.width / 2.0 - count as f32 * size / 2.0 + index as f32 * size + 2.0 * s,
                        8.0 * s,
                        size - 4.0 * s,
                        64.0 * s,
                    ),
                    text.into(),
                ));
                index += 1;
            }
        }
        if self.adding {
            let pane = self.content_pane();
            let types = self.types();
            let height = (types.len() + 1).div_ceil(3) as f32 * 56.0 * s;
            let top = pane.y + pane.height - (pane.height - height).max(0.0) / 2.0 + self.selection_scroll;
            let entries = types
                .into_iter()
                .enumerate()
                .map(|(index, class)| (Hit::Type(index), format!("@filter.{}", class.to_lowercase())))
                .chain(std::iter::once((Hit::DefaultOres, "@filter.defaultores".into())));
            for (index, (hit, label)) in entries.enumerate() {
                let bounds = Bounds::new(
                    pane.x + (index % 3) as f32 * 195.0 * s,
                    top - (index / 3 + 1) as f32 * 56.0 * s,
                    195.0 * s,
                    56.0 * s,
                );
                if bounds.y + bounds.height > pane.y && bounds.y < pane.y + pane.height {
                    out.push((hit, bounds, label));
                }
            }
        } else if let Some((_, selection)) = self.picker {
            let pane = self.content_pane();
            let air = world.block_ref(Blocks::AIR);
            let blocks: Vec<_> = world
                .blocks
                .iter()
                .filter(|block| selection.accepts(block, &air))
                .collect();
            let height = blocks.len().div_ceil(10) as f32 * 38.0 * s;
            let top = pane.y + pane.height - (pane.height - height).max(0.0) / 2.0 + self.selection_scroll;
            for (index, block) in blocks.into_iter().enumerate() {
                let bounds = Bounds::new(
                    pane.x + ((index % 10) as f32 * 38.0 + 3.0) * s,
                    top - ((index / 10 + 1) as f32 * 38.0 - 3.0) * s,
                    32.0 * s,
                    32.0 * s,
                );
                if bounds.y + bounds.height > pane.y && bounds.y < pane.y + pane.height {
                    out.push((Hit::Block(block.reference()), bounds, String::new()));
                }
            }
        } else {
            self.filter_controls(&mut out);
        }
        out
    }
    fn control_at(&self, world: &World) -> Option<(Hit, Bounds)> {
        let [x, y] = self.pointer;
        let in_pane = self.content_pane().contains(x, y);
        self.controls(world).into_iter().find_map(|(hit, bounds, _)| {
            let footer = matches!(
                hit,
                Hit::Back | Hit::Apply | Hit::Randomize | Hit::Edit | Hit::Add
            );
            (hit != Hit::Card && (footer || in_pane) && bounds.contains(x, y)).then_some((hit, bounds))
        })
    }
    fn hit(&self, world: &World) -> Option<Hit> {
        self.control_at(world).map(|(hit, _)| hit)
    }

    pub fn tooltip_targets(&mut self, world: &World, bundle: &Bundle) -> Vec<TooltipTarget> {
        if self.edit_shown || self.adding {
            return Vec::new();
        }
        let pane = self.content_pane();
        let mut targets = Vec::new();
        let mut previous = std::mem::take(&mut self.tips);
        for (hit, mut bounds, _) in self.controls(world) {
            let label = match &hit {
                Hit::Reseed(_) => bundle.resolve("@editor.randomize"),
                Hit::Up(_) => bundle.resolve("@editor.moveup"),
                Hit::Down(_) => bundle.resolve("@editor.movedown"),
                Hit::Duplicate(_) => bundle.resolve("@editor.copy"),
                Hit::Remove(_) => bundle.resolve("@waves.remove"),
                Hit::Block(block) if *block == world.block_ref(Blocks::AIR) => bundle.resolve("@none"),
                Hit::Block(block) => &world.resolve_block(block).content.localized_name,
                _ => continue,
            };
            let top = (bounds.y + bounds.height).min(pane.y + pane.height);
            bounds.y = bounds.y.max(pane.y);
            bounds.height = top - bounds.y;
            if bounds.height <= 0.0 {
                continue;
            }
            let tooltip = if let Some(index) = previous.iter().position(|(old, _)| *old == hit) {
                previous.swap_remove(index).1
            } else {
                Tooltip::new(label)
            };
            self.tips.push((hit, tooltip.clone()));
            targets.push(TooltipTarget { tooltip, bounds });
        }
        targets
    }

    // FilterOption.BlockOption binds the extra mouse buttons to the image button.
    pub fn block_shortcut(
        &mut self,
        event: &UiInput,
        world: &World,
        clipboard: Option<&str>,
    ) -> Option<String> {
        if self.edit_shown || self.adding || self.picker.is_some() {
            return None;
        }
        let copy = matches!(event, UiInput::PointerMiddleDown | UiInput::PointerMiddleUp);
        if matches!(event, UiInput::PointerMiddleDown | UiInput::PointerRightDown) {
            self.block_press = None;
            if let Some(Hit::Option(filter, option)) = self.hit(world) {
                if matches!(self.filters[filter].options()[option], FilterOption::Block { .. }) {
                    self.block_press = Some((filter, option, copy));
                }
            }
            return None;
        }
        let (filter, option, middle) = self.block_press.take()?;
        if middle != copy || self.hit(world) != Some(Hit::Option(filter, option)) {
            return None;
        }
        let FilterOption::Block {
            name,
            value,
            selection,
        } = self.filters[filter].options().remove(option)
        else {
            unreachable!()
        };
        if copy {
            return Some(world.resolve_block(&value).name.clone());
        }
        let text = clipboard?;
        let block = world.blocks.iter().find(|block| block.name.as_str() == text)?;
        if selection.accepts(block, &world.block_ref(Blocks::AIR)) {
            self.filters[filter].set_option(
                name,
                FilterOption::Block {
                    name,
                    value: block.reference(),
                    selection,
                },
            );
            self.update_preview(world);
        }
        None
    }

    fn edit_pane(&self) -> Bounds {
        Bounds::new(
            0.0,
            80.0 * self.scale,
            self.width,
            self.height - 144.0 * self.scale,
        )
    }

    fn edit_panel(&self) -> Bounds {
        let height = if self.applied { 180.0 } else { 240.0 } * self.scale;
        let pane = self.edit_pane();
        Bounds::new(
            (self.width - 280.0 * self.scale) / 2.0,
            pane.y + pane.height - height - (pane.height - height).max(0.0) / 2.0 + self.edit_scroll,
            280.0 * self.scale,
            height,
        )
    }

    fn edit_controls(&self) -> Vec<(EditHit, Bounds, &'static str, &'static str)> {
        let s = self.scale;
        let panel = self.edit_panel();
        let mut out = vec![(
            EditHit::Back,
            Bounds::new((self.width - 210.0 * s) / 2.0, 8.0 * s, 210.0 * s, 64.0 * s),
            "@back",
            "left",
        )];
        for (index, (hit, label, icon)) in [
            (EditHit::Copy, "@copy.clipboard", "copy"),
            (EditHit::Paste, "@load.clipboard", "download"),
            (EditHit::Clear, "@clear", "none"),
            (EditHit::Reset, "@settings.reset", "refresh"),
        ]
        .into_iter()
        .enumerate()
        {
            if hit == EditHit::Reset && self.applied {
                continue;
            }
            out.push((
                hit,
                Bounds::new(
                    panel.x,
                    panel.y + panel.height - (index + 1) as f32 * 60.0 * s,
                    280.0 * s,
                    60.0 * s,
                ),
                label,
                icon,
            ));
        }
        out
    }

    fn edit_hit(&self) -> Option<EditHit> {
        self.edit_controls()
            .into_iter()
            .find(|(hit, bounds, _, _)| {
                (*hit != EditHit::Paste || self.clipboard_available)
                    && (*hit == EditHit::Back || self.edit_pane().contains(self.pointer[0], self.pointer[1]))
                    && bounds.contains(self.pointer[0], self.pointer[1])
            })
            .map(|(hit, _, _, _)| hit)
    }

    fn input_edit(&mut self, event: UiInput, world: &World) -> Vec<GenerateCommand> {
        let mut commands = Vec::new();
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => self.edit_pressed = self.edit_hit(),
            UiInput::PointerUp => {
                let pressed = self.edit_pressed.take();
                if pressed == self.edit_hit() {
                    match pressed {
                        Some(EditHit::Back) => self.edit_shown = false,
                        Some(EditHit::Copy) => {
                            self.edit_shown = false;
                            commands.push(GenerateCommand::Copy);
                        }
                        Some(EditHit::Paste) => {
                            self.edit_shown = false;
                            commands.push(GenerateCommand::Paste);
                        }
                        Some(EditHit::Clear) => {
                            self.edit_shown = false;
                            self.filters.clear();
                            self.selected = None;
                            self.update_preview(world);
                        }
                        Some(EditHit::Reset) => {
                            self.edit_shown = false;
                            commands.push(GenerateCommand::Reset);
                        }
                        None => {}
                    }
                }
            }
            UiInput::KeyEscape => {
                self.edit_shown = false;
                self.edit_pressed = None;
            }
            UiInput::Scroll { amount } => {
                let pane = self.edit_pane();
                let height = self.edit_panel().height;
                self.edit_scroll = (self.edit_scroll + amount * pane.height.min(pane.height * 0.9 / 4.0))
                    .clamp(0.0, (height - pane.height).max(0.0));
            }
            _ => {}
        }
        commands
    }

    fn drag_slider(&mut self, index: usize, bounds: Bounds) {
        let filter = &mut self.filters[self.selected.unwrap()];
        let FilterOption::Slider {
            name, min, max, step, ..
        } = filter.options()[index]
        else {
            unreachable!()
        };
        // Arc Slider: 4px at each end of the track and a 29px knob.
        let fraction = (self.pointer[0] - bounds.x - 18.5 * self.scale) / (bounds.width - 37.0 * self.scale);
        let value = min + fraction * (max - min);
        let value = ((value / step).round() * step).clamp(min, max);
        filter.set_option(
            name,
            FilterOption::Slider {
                name,
                value,
                min,
                max,
                step,
            },
        );
    }
    pub fn input(
        &mut self,
        event: UiInput,
        world: &mut World,
        registry: &ContentRegistry,
    ) -> Vec<GenerateCommand> {
        if self.edit_shown {
            return self.input_edit(event, world);
        }
        let mut commands = Vec::new();
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if let Some((index, bounds)) = self.slider {
                    self.drag_slider(index, bounds);
                }
                if let Some(index) = self.dragging_mirror {
                    self.drag_mirror(index, world);
                }
            }
            UiInput::Scroll { amount } => self.scroll_filters(world, amount),
            UiInput::KeyEscape => self.back(&mut commands),
            UiInput::PointerDown => {
                self.block_press = None;
                let control = self.control_at(world);
                if let Some((Hit::Option(filter, option), bounds)) = &control {
                    self.selected = Some(*filter);
                    if matches!(
                        self.filters[*filter].options()[*option],
                        FilterOption::Slider { .. }
                    ) {
                        self.slider = Some((*option, *bounds));
                        self.drag_slider(*option, *bounds);
                    }
                }
                self.pressed = control.map(|(hit, _)| hit);
                if self.pressed.is_none() {
                    self.dragging_mirror = self.hit_mirror();
                    if let Some(index) = self.dragging_mirror {
                        self.drag_mirror(index, world);
                    }
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                // Slider.released runs even if the pointer left the card.
                if let Some((index, bounds)) = self.slider.take() {
                    self.drag_slider(index, bounds);
                    self.update_preview(world);
                    return commands;
                }
                if let Some(index) = self.dragging_mirror.take() {
                    self.drag_mirror(index, world);
                    return commands;
                }
                if pressed != self.hit(world) {
                    return commands;
                }
                match pressed {
                    Some(Hit::Back) => self.back(&mut commands),
                    Some(Hit::Apply) => commands.push(GenerateCommand::Apply),
                    Some(Hit::Edit) => {
                        self.edit_shown = true;
                        self.edit_pressed = None;
                        self.edit_scroll = 0.0;
                    }
                    Some(Hit::Randomize) => {
                        for filter in &mut self.filters {
                            filter.randomize(&mut world.rng);
                        }
                        self.update_preview(world);
                    }
                    Some(Hit::Add) => {
                        self.adding = true;
                        self.selection_scroll = 0.0;
                    }
                    Some(Hit::Type(index)) => {
                        let mut filter = Filter::default_type(self.types()[index], registry);
                        filter.randomize(&mut world.rng);
                        self.filters.push(filter);
                        self.selected = Some(self.filters.len() - 1);
                        self.adding = false;
                        self.update_preview(world);
                    }
                    Some(Hit::DefaultOres) => {
                        crate::maps::maps::add_default_ores(&mut self.filters, world);
                        self.adding = false;
                        self.update_preview(world);
                    }
                    Some(Hit::Card) => unreachable!(),
                    Some(Hit::Code(index)) => self.editing_logic = Some(index),
                    Some(Hit::Reseed(index)) => {
                        self.filters[index].randomize(&mut world.rng);
                        self.update_preview(world);
                    }
                    Some(Hit::Duplicate(index)) => {
                        let mut copy = self.filters[index].clone();
                        copy.randomize(&mut world.rng);
                        self.filters.insert(index + 1, copy);
                        self.selected = Some(index + 1);
                        self.update_preview(world);
                    }
                    Some(Hit::Remove(index)) => {
                        self.filters.remove(index);
                        self.selected = match self.selected {
                            Some(i) if i == index => None,
                            Some(i) if i > index => Some(i - 1),
                            other => other,
                        };
                        self.update_preview(world);
                    }
                    Some(Hit::Up(index)) => self.move_filter(index, index - 1, world),
                    Some(Hit::Down(index)) => self.move_filter(index, index + 1, world),
                    Some(Hit::Option(filter, index)) => match self.filters[filter].options().remove(index) {
                        FilterOption::Block { selection, .. } => {
                            self.picker = Some((index, selection));
                            self.selection_scroll = 0.0;
                        }
                        FilterOption::Toggle { name, value } => {
                            self.filters[filter]
                                .set_option(name, FilterOption::Toggle { name, value: !value });
                            self.update_preview(world);
                        }
                        FilterOption::Slider { .. } => {}
                    },
                    Some(Hit::Block(value)) => {
                        let (index, selection) = self.picker.take().unwrap();
                        let filter = &mut self.filters[self.selected.unwrap()];
                        let name = filter.options()[index].name();
                        filter.set_option(
                            name,
                            FilterOption::Block {
                                name,
                                value,
                                selection,
                            },
                        );
                        self.update_preview(world);
                    }
                    None => {}
                }
            }
            _ => {}
        }
        commands
    }
    pub fn draw(&self, list: &mut DrawList, world: &World, bundle: &Bundle, styles: &Styles) {
        let dialog = styles.get("defaultDialog");
        let panel = Bounds::new(0.0, 0.0, self.width, self.height);
        dialog
            .drawable("stageBackground")
            .unwrap()
            .draw(list, panel, self.scale, 1.0);
        dialog
            .drawable("background")
            .unwrap()
            .draw(list, panel, self.scale, 1.0);
        list.color = rgba(0xffd37fff);
        list.rect(
            20.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 40.0 * self.scale,
            3.0 * self.scale,
        );
        let title = if self.adding {
            "@add".to_owned()
        } else if let Some((index, _)) = self.picker {
            format!(
                "@filter.option.{}",
                self.filters[self.selected.unwrap()].options()[index].name()
            )
        } else {
            "@editor.generate".to_owned()
        };
        list.text(
            bundle.resolve(&title),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        if !self.adding && self.picker.is_none() {
            if self.filters.is_empty() {
                list.color = WHITE;
                list.text_wrapped(
                    bundle.resolve("@filters.empty"),
                    [
                        self.filter_pane().x + 6.0 * self.scale,
                        self.height - 80.0 * self.scale,
                    ],
                    200.0 * self.scale,
                    self.scale,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                );
            }
            let tiles = if self.filters.is_empty() {
                &world.tiles
            } else {
                self.preview.as_ref().unwrap()
            };
            let bounds = self.preview_bounds(tiles);
            if bounds.width > 0.0 && bounds.height > 0.0 {
                let border = 3.0 * self.scale;
                list.color = crate::graphics::Pal::GRAY;
                list.rect(
                    bounds.x - border,
                    bounds.y - border,
                    bounds.width + 2.0 * border,
                    bounds.height + 2.0 * border,
                );
                let unit = bounds.width / tiles.width as f32;
                for tile in tiles {
                    list.color = rgba(crate::graphics::minimap_renderer::map_color_for(
                        world,
                        &tile.block,
                        &tile.floor,
                        &tile.overlay,
                        crate::game::team::DERELICT,
                    ));
                    list.rect(
                        bounds.x + tile.x as f32 * unit,
                        bounds.y + tile.y as f32 * unit,
                        unit,
                        unit,
                    );
                }
                for filter in &self.filters {
                    let FilterKind::Mirror(mirror) = &filter.kind else {
                        continue;
                    };
                    let px = bounds.x + mirror.axis_x.clamp(0.0, 1.0) * bounds.width;
                    let py = bounds.y + mirror.axis_y.clamp(0.0, 1.0) * bounds.height;
                    let mut forward = Vec2::ZERO;
                    forward.trns_exact(mirror.angle as f32 - 90.0, 99_999.0);
                    let mut backward = Vec2::new(-forward.x, -forward.y);
                    MirrorFilter::clip_half_line(
                        &mut forward,
                        bounds.x - px,
                        bounds.y - py,
                        bounds.x + bounds.width - px,
                        bounds.y + bounds.height - py,
                    );
                    MirrorFilter::clip_half_line(
                        &mut backward,
                        bounds.x - px,
                        bounds.y - py,
                        bounds.x + bounds.width - px,
                        bounds.y + bounds.height - py,
                    );
                    list.stroke = 8.0 * self.scale;
                    list.color = rgba(0x454545ff);
                    list.line(
                        [px + forward.x, py + forward.y],
                        [px + backward.x, py + backward.y],
                    );
                    list.stroke = 3.0 * self.scale;
                    list.color = rgba(0xffd37fff);
                    list.line(
                        [px + forward.x, py + forward.y],
                        [px + backward.x, py + backward.y],
                    );
                }
            }
        }
        let s = self.scale;
        let pane = self.content_pane();
        let mut clipped = false;
        for (hit, bounds, label) in self.controls(world) {
            let footer = matches!(
                hit,
                Hit::Back | Hit::Apply | Hit::Randomize | Hit::Edit | Hit::Add
            );
            if !footer && !clipped {
                list.push_clip(pane.rect());
                clipped = true;
            }
            let [px, py] = self.pointer;
            let pressed = !self.edit_shown && self.pressed.as_ref() == Some(&hit);
            let over = !self.edit_shown && bounds.contains(px, py) && (footer || pane.contains(px, py));
            let state = if pressed {
                "down"
            } else if over {
                "over"
            } else {
                "up"
            };
            let center = [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0];
            list.color = WHITE;
            match hit {
                Hit::Back | Hit::Apply | Hit::Randomize | Hit::Edit | Hit::Add => {
                    styles
                        .get("defaultt")
                        .drawable(state)
                        .unwrap()
                        .draw(list, bounds, s, 1.0);
                    let icon = match hit {
                        Hit::Back => "left",
                        Hit::Apply => "ok",
                        Hit::Randomize => "refresh",
                        Hit::Edit => "edit",
                        Hit::Add => "add",
                        _ => unreachable!(),
                    };
                    crate::ui::icon_draw::centered_font(
                        list,
                        icon_code(icon).unwrap(),
                        crate::ui::fonts::icon_font(icon),
                        [bounds.x + 24.0 * s, center[1]],
                    );
                    list.text_wrapped(
                        bundle.resolve(&label),
                        [center[0] + 18.0 * s, center[1]],
                        bounds.width - 48.0 * s,
                        s,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
                Hit::Card => {
                    crate::ui::styles::Drawable::Atlas("pane").draw(list, bounds, s, 1.0);
                    let y = bounds.y + bounds.height - 42.0 * s;
                    list.color = crate::graphics::Pal::GRAY;
                    list.rect(bounds.x, y, bounds.width, 42.0 * s);
                    list.color = WHITE;
                    list.text_wrapped(
                        bundle.resolve(&label),
                        [bounds.x + 6.0 * s, y + 21.0 * s],
                        94.0 * s,
                        s,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
                Hit::Reseed(_) | Hit::Duplicate(_) | Hit::Remove(_) | Hit::Up(_) | Hit::Down(_) => {
                    let icon = match hit {
                        Hit::Reseed(_) => "refresh",
                        Hit::Duplicate(_) => "copy",
                        Hit::Remove(_) => "cancel",
                        Hit::Up(_) => "upOpen",
                        Hit::Down(_) => "downOpen",
                        _ => unreachable!(),
                    };
                    list.color = styles
                        .get("geni")
                        .color(if pressed { "imageDownColor" } else { "imageUpColor" })
                        .unwrap();
                    crate::ui::icon_draw::centered(list, icon_code(icon).unwrap(), center);
                }
                Hit::Type(_) | Hit::DefaultOres => {
                    styles
                        .get("flatt")
                        .drawable(state)
                        .unwrap()
                        .draw(list, bounds, s, 1.0);
                    let icon_center = [bounds.x + 19.0 * s, center[1]];
                    if let Hit::Type(index) = hit {
                        let id = match self.types()[index] {
                            "noise" => Blocks::PEBBLES,
                            "scatter" => Blocks::BOULDER,
                            "terrain" => Blocks::STONE_WALL,
                            "distort" => Blocks::TENDRILS,
                            "riverNoise" => Blocks::WATER,
                            "ore" => Blocks::ORE_COPPER,
                            "oreMedian" => Blocks::ORE_LEAD,
                            "median" => Blocks::SPORE_PINE,
                            "blend" => Blocks::SAND,
                            "mirror" => Blocks::METAL_FLOOR5,
                            "clear" => Blocks::SNOW,
                            "coreSpawn" => Blocks::CORE_SHARD,
                            "enemySpawn" => Blocks::SPAWN,
                            "spawnPath" => Blocks::CORE_ZONE,
                            "logic" => Blocks::MICRO_PROCESSOR,
                            _ => unreachable!(),
                        };
                        self.draw_block(list, world, &world.block_ref(id), icon_center, 24.0);
                    } else {
                        crate::ui::icon_draw::centered(list, icon_code("refresh").unwrap(), icon_center);
                    }
                    list.text_wrapped(
                        bundle.resolve(&label),
                        [bounds.x + 36.0 * s, center[1]],
                        bounds.width - 40.0 * s,
                        s,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
                Hit::Block(block) => self.draw_block(list, world, &block, center, 32.0),
                Hit::Code(_) => {
                    styles
                        .get("defaultb")
                        .drawable(state)
                        .unwrap()
                        .draw(list, bounds, s, 1.0);
                    crate::ui::icon_draw::centered(list, icon_code("pencil").unwrap(), center);
                    list.text(
                        bundle.resolve(&label),
                        [bounds.x + bounds.width + 4.0 * s, center[1]],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
                Hit::Option(filter, index) => match self.filters[filter].options().remove(index) {
                    FilterOption::Slider { value, min, max, .. } => {
                        let slider = styles.get("defaultSlider");
                        let fraction = ((value - min) / (max - min)).clamp(0.0, 1.0);
                        let track = Bounds::new(bounds.x, center[1] - 13.5 * s, bounds.width, 27.0 * s);
                        let knob = Bounds::new(
                            bounds.x + 4.0 * s + fraction * (bounds.width - 37.0 * s),
                            bounds.y,
                            29.0 * s,
                            42.0 * s,
                        );
                        let knob_state = if pressed {
                            "knobDown"
                        } else if over {
                            "knobOver"
                        } else {
                            "knob"
                        };
                        slider.drawable("background").unwrap().draw(list, track, s, 1.0);
                        slider.drawable(knob_state).unwrap().draw(list, knob, s, 1.0);
                        list.text_wrapped(
                            bundle.resolve(&label),
                            [bounds.x + 11.0 * s, center[1]],
                            bounds.width - 86.0 * s,
                            s,
                            align::LEFT,
                            FontKind::Outline,
                        );
                        list.text(
                            crate::arc::util::strings::auto_fixed(value, 2),
                            [bounds.x + bounds.width - 11.0 * s, center[1]],
                            s,
                            0.0,
                            align::RIGHT,
                            FontKind::Outline,
                        );
                    }
                    FilterOption::Block { value, .. } => {
                        styles
                            .get("defaultb")
                            .drawable(state)
                            .unwrap()
                            .draw(list, bounds, s, 1.0);
                        self.draw_block(list, world, &value, center, 24.0);
                        list.text_wrapped(
                            bundle.resolve(&label),
                            [bounds.x + bounds.width + 4.0 * s, center[1]],
                            212.0 * s,
                            s,
                            align::LEFT,
                            FontKind::Default,
                        );
                    }
                    FilterOption::Toggle { value, .. } => {
                        let key = match (value, over) {
                            (true, true) => "checkboxOnOver",
                            (true, false) => "checkboxOn",
                            (false, true) => "checkboxOver",
                            (false, false) => "checkboxOff",
                        };
                        styles.get("defaultCheck").drawable(key).unwrap().draw(
                            list,
                            Bounds::new(bounds.x, center[1] - 14.0 * s, 28.0 * s, 28.0 * s),
                            s,
                            1.0,
                        );
                        list.text(
                            bundle.resolve(&label),
                            [bounds.x + 36.0 * s, center[1]],
                            s,
                            0.0,
                            align::LEFT,
                            FontKind::Default,
                        );
                    }
                },
            }
        }
        if clipped {
            list.pop_clip();
        }
        if self.edit_shown {
            self.draw_edit(list, bundle, styles);
        }
        list.reset();
    }

    fn draw_block(
        &self,
        list: &mut DrawList,
        world: &World,
        block: &ContentRef,
        center: [f32; 2],
        size: f32,
    ) {
        if *block == world.block_ref(Blocks::AIR) {
            crate::ui::icon_draw::centered(list, icon_code("none").unwrap(), center);
        } else if let Some(icon) = &world.resolve_block(block).content.ui_icon {
            list.sprite(
                &icon.name,
                center[0],
                center[1],
                size * self.scale,
                size * self.scale,
                0.0,
            );
        }
    }

    fn draw_edit(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let s = self.scale;
        let bounds = Bounds::new(0.0, 0.0, self.width, self.height);
        let dialog = styles.get("defaultDialog");
        dialog
            .drawable("stageBackground")
            .unwrap()
            .draw(list, bounds, s, 1.0);
        dialog.drawable("background").unwrap().draw(list, bounds, s, 1.0);
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve("@editor.export"),
            [self.width / 2.0, self.height - 30.0 * s],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(20.0 * s, self.height - 54.0 * s, self.width - 40.0 * s, 3.0 * s);
        list.push_clip(self.edit_pane().rect());
        crate::ui::styles::Drawable::Atlas("button").draw(list, self.edit_panel(), s, 1.0);
        list.pop_clip();
        for (hit, bounds, label, icon) in self.edit_controls() {
            let back = hit == EditHit::Back;
            if !back {
                list.push_clip(self.edit_pane().rect());
            }
            let enabled = hit != EditHit::Paste || self.clipboard_available;
            let state = if enabled && self.edit_pressed == Some(hit) {
                "down"
            } else if enabled && bounds.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get(if back { "defaultt" } else { "flatt" })
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            list.color = if enabled {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            crate::ui::icon_draw::centered_font(
                list,
                icon_code(icon).unwrap(),
                crate::ui::fonts::icon_font(icon),
                [bounds.x + 28.0 * s, bounds.y + bounds.height / 2.0],
            );
            list.text(
                bundle.resolve(label),
                [bounds.x + 52.0 * s, bounds.y + bounds.height / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            if !back {
                list.pop_clip();
            }
        }
    }
}

pub(super) fn button(
    list: &mut DrawList,
    styles: &Styles,
    bounds: Bounds,
    scale: f32,
    pressed: bool,
    checked: bool,
    over: bool,
) {
    let state = if pressed {
        "down"
    } else if checked {
        "checked"
    } else if over {
        "over"
    } else {
        "up"
    };
    if let Some(drawable) = styles.get("flatTogglet").drawable(state) {
        drawable.draw(list, bounds, scale, 1.0);
    }
}
