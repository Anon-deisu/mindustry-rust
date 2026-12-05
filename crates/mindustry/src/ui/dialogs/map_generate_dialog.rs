// Source: core/src/mindustry/editor/MapGenerateDialog.java
use crate::{
    ctype::ContentRef,
    arc::math::Vec2,
    content::{Blocks, ContentRegistry},
    core::World,
    graphics::draw::{DrawList, FontKind, align},
    maps::filters::{
        BlockOption, Filter, FilterContentView, FilterKind, FilterOption, GenerateInput,
        MirrorFilter,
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
    Select(usize),
    Remove(usize),
    Up(usize),
    Down(usize),
    Type(usize),
    Option(usize),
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
    slider: Option<usize>,
    dragging_mirror: Option<usize>,
    pressed: Option<Hit>,
    pointer: [f32; 2],
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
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
            dragging_mirror: None,
            pressed: None,
            pointer: [0.0; 2],
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
        }
    }
    pub fn show(&mut self, world: &World) {
        self.shown = true;
        self.edit_shown = false;
        self.edit_pressed = None;
        self.edit_scroll = 0.0;
        self.adding = false;
        self.picker = None;
        self.update_preview(world);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.edit_scroll = self.edit_scroll.clamp(
            0.0,
            (self.edit_panel().height - self.edit_pane().height).max(0.0),
        );
    }
    pub fn copy_text(&self, registry: &ContentRegistry, blocks: &BlockStore) -> Result<String, String> {
        crate::maps::maps::write_filters(&self.filters, registry, blocks)
    }
    pub fn paste_text(
        &mut self,
        text: &str,
        registry: &ContentRegistry,
        world: &World,
    ) -> Result<(), String> {
        let values: Vec<serde_json::Value> =
            serde_json::from_str(text).map_err(|error| error.to_string())?;
        self.filters = values
            .iter()
            .map(|value| Filter::from_json(value, registry))
            .collect::<Result<_, _>>()?;
        self.selected = None;
        self.update_preview(world);
        Ok(())
    }
    pub fn update_preview(&mut self, world: &World) {
        // Preview filter buffers contain values only; live Tile identities,
        // occupants and entity lookup arrays must not be copied into them.
        let mut tiles = Tiles::new(world.width(), world.height(), world.block_ref(Blocks::AIR));
        for (source, target) in world.tiles.iter().zip(tiles.iter_mut()) {
            target.block = source.block.clone();
            target.floor = source.floor.clone();
            target.overlay = source.overlay.clone();
            target.set_packed_data(source.get_packed_data());
        }
        let content = FilterContentView {
            blocks: &world.blocks,
            environment: &world.environment,
            air: world.block_ref(Blocks::AIR),
            spawn: world.block_ref(Blocks::SPAWN),
        };
        for filter in &mut self.filters {
            let mut output = Vec::with_capacity(tiles.array.len());
            for tile in &tiles {
                let mut input = GenerateInput::from_tile(tile, tiles.width, tiles.height);
                filter.apply_tile(&mut input, &tiles, &content);
                output.push(input);
            }
            for (tile, input) in tiles.array.iter_mut().zip(output) {
                tile.floor = input.floor;
                tile.overlay = input.overlay;
                if !world.resolve_block(&tile.block).synthetic()
                    && !world.resolve_block(&input.block).synthetic()
                {
                    tile.block = input.block;
                }
                tile.set_packed_data(input.packed_data);
            }
        }
        self.preview = Some(tiles);
    }
    fn preview_bounds(&self) -> Option<Bounds> {
        let tiles = self.preview.as_ref()?;
        let available = Bounds::new(
            310.0 * self.scale,
            90.0 * self.scale,
            self.width - 680.0 * self.scale,
            self.height - 180.0 * self.scale,
        );
        let unit =
            (available.width / tiles.width as f32).min(available.height / tiles.height as f32);
        Some(Bounds::new(
            available.x + (available.width - tiles.width as f32 * unit) / 2.0,
            available.y + (available.height - tiles.height as f32 * unit) / 2.0,
            tiles.width as f32 * unit,
            tiles.height as f32 * unit,
        ))
    }
    fn hit_mirror(&self) -> Option<usize> {
        if self.adding || self.picker.is_some() {
            return None;
        }
        let bounds = self.preview_bounds()?;
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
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
            let next =
                ((self.pointer[0] - px) * direction.y - (self.pointer[1] - py) * direction.x).abs();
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
        let bounds = self.preview_bounds().unwrap();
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
    fn options(&self) -> Vec<FilterOption> {
        self.selected
            .map_or_else(Vec::new, |index| self.filters[index].options())
    }
    fn option_bounds(&self, index: usize) -> Bounds {
        Bounds::new(
            self.width - 348.0 * self.scale,
            self.height - (168.0 + index as f32 * 44.0) * self.scale,
            328.0 * self.scale,
            40.0 * self.scale,
        )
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
        // Original footer cells are 180 x 64 with two pixels of padding.
        let size = 184.0 * s;
        let count = if self.applied { 5 } else { 4 };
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
                    180.0 * s,
                    64.0 * s,
                ),
                text.into(),
            ));
            index += 1;
        }
        if self.adding {
            for (index, class) in self.types().into_iter().enumerate() {
                out.push((
                    Hit::Type(index),
                    Bounds::new(
                        self.width / 2.0 - 270.0 * s + (index % 3) as f32 * 180.0 * s,
                        self.height / 2.0 + 160.0 * s - (index / 3 + 1) as f32 * 60.0 * s,
                        178.0 * s,
                        58.0 * s,
                    ),
                    format!("@filter.{}", class.to_lowercase()),
                ));
            }
        } else if let Some((_, selection)) = self.picker {
            let pane = Bounds::new(
                self.width / 2.0 - 200.0 * s,
                90.0 * s,
                400.0 * s,
                self.height - 180.0 * s,
            );
            let air = world.block_ref(Blocks::AIR);
            for (index, block) in world
                .blocks
                .iter()
                .filter(|block| selection.accepts(block, &air))
                .enumerate()
            {
                let bounds = Bounds::new(
                    pane.x + (index % 8) as f32 * 50.0 * s,
                    pane.y + pane.height - (index / 8 + 1) as f32 * 50.0 * s + self.scroll,
                    50.0 * s,
                    50.0 * s,
                );
                if bounds.y >= pane.y && bounds.y + bounds.height <= pane.y + pane.height {
                    out.push((Hit::Block(block.reference()), bounds, String::new()));
                }
            }
        } else {
            for (index, filter) in self.filters.iter().enumerate() {
                let y = self.height - (126.0 + index as f32 * 62.0) * s + self.scroll;
                if y < 80.0 * s || y + 60.0 * s > self.height - 65.0 * s {
                    continue;
                }
                out.push((
                    Hit::Select(index),
                    Bounds::new(16.0 * s, y, 188.0 * s, 60.0 * s),
                    format!("@filter.{}", filter.class_tag().to_lowercase()),
                ));
                out.push((
                    Hit::Remove(index),
                    Bounds::new(206.0 * s, y, 48.0 * s, 60.0 * s),
                    String::new(),
                ));
                if index > 0 {
                    out.push((
                        Hit::Up(index),
                        Bounds::new(256.0 * s, y + 30.0 * s, 40.0 * s, 30.0 * s),
                        String::new(),
                    ));
                }
                if index + 1 < self.filters.len() {
                    out.push((
                        Hit::Down(index),
                        Bounds::new(256.0 * s, y, 40.0 * s, 30.0 * s),
                        String::new(),
                    ));
                }
            }
            for (index, option) in self.options().into_iter().enumerate() {
                out.push((
                    Hit::Option(index),
                    self.option_bounds(index),
                    format!("@filter.option.{}", option.name()),
                ));
            }
        }
        out
    }
    fn hit(&self, world: &World) -> Option<Hit> {
        self.controls(world)
            .into_iter()
            .find(|(_, bounds, _)| bounds.contains(self.pointer[0], self.pointer[1]))
            .map(|(hit, _, _)| hit)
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
            pane.y + pane.height - height - (pane.height - height).max(0.0) / 2.0
                + self.edit_scroll,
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
                    && (*hit == EditHit::Back
                        || self.edit_pane().contains(self.pointer[0], self.pointer[1]))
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
                self.edit_scroll = (self.edit_scroll
                    + amount * pane.height.min(pane.height * 0.9 / 4.0))
                .clamp(0.0, (height - pane.height).max(0.0));
            }
            _ => {}
        }
        commands
    }

    fn drag_slider(&mut self, index: usize, world: &World) {
        let FilterOption::Slider {
            name,
            min,
            max,
            step,
            ..
        } = self.options()[index]
        else {
            return;
        };
        let bounds = self.option_bounds(index);
        let value = min
            + ((self.pointer[0] - bounds.x - 145.0 * self.scale)
                / (bounds.width - 155.0 * self.scale))
                .clamp(0.0, 1.0)
                * (max - min);
        let value = (value / step).round() * step;
        self.filters[self.selected.unwrap()].set_option(
            name,
            FilterOption::Slider {
                name,
                value,
                min,
                max,
                step,
            },
        );
        self.update_preview(world);
    }
    pub fn input(&mut self, event: UiInput, world: &mut World, registry: &ContentRegistry) -> Vec<GenerateCommand> {
        if self.edit_shown {
            return self.input_edit(event, world);
        }
        let mut commands = Vec::new();
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if let Some(index) = self.slider {
                    self.drag_slider(index, world);
                }
                if let Some(index) = self.dragging_mirror {
                    self.drag_mirror(index, world);
                }
            }
            UiInput::Scroll { amount } => {
                self.scroll = (self.scroll + amount * 40.0 * self.scale).max(0.0)
            }
            UiInput::KeyEscape => {
                if self.adding || self.picker.is_some() {
                    self.adding = false;
                    self.picker = None;
                } else if !self.applied {
                    commands.push(GenerateCommand::Store);
                } else {
                    self.shown = false;
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(world);
                if self.pressed.is_none() {
                    self.dragging_mirror = self.hit_mirror();
                    if let Some(index) = self.dragging_mirror {
                        self.drag_mirror(index, world);
                    }
                }
                if let Some(Hit::Option(index)) = self.pressed {
                    if matches!(self.options()[index], FilterOption::Slider { .. }) {
                        self.slider = Some(index);
                        self.drag_slider(index, world);
                    }
                }
            }
            UiInput::PointerUp => {
                self.slider = None;
                if let Some(index) = self.dragging_mirror.take() {
                    self.drag_mirror(index, world);
                }
                let pressed = self.pressed.take();
                if pressed != self.hit(world) {
                    return commands;
                }
                match pressed {
                    Some(Hit::Back) => {
                        if self.adding || self.picker.is_some() {
                            self.adding = false;
                            self.picker = None;
                        } else if !self.applied {
                            commands.push(GenerateCommand::Store);
                        } else {
                            self.shown = false;
                        }
                    }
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
                        self.adding = !self.adding;
                        self.picker = None;
                    }
                    Some(Hit::Type(index)) => {
                        let mut filter = Filter::default_type(self.types()[index], registry);
                        filter.randomize(&mut world.rng);
                        self.filters.push(filter);
                        self.selected = Some(self.filters.len() - 1);
                        self.adding = false;
                        self.update_preview(world);
                    }
                    Some(Hit::Select(index)) => self.selected = Some(index),
                    Some(Hit::Remove(index)) => {
                        self.filters.remove(index);
                        self.selected = None;
                        self.update_preview(world);
                    }
                    Some(Hit::Up(index)) => {
                        self.filters.swap(index, index - 1);
                        self.selected = Some(index - 1);
                        self.update_preview(world);
                    }
                    Some(Hit::Down(index)) => {
                        self.filters.swap(index, index + 1);
                        self.selected = Some(index + 1);
                        self.update_preview(world);
                    }
                    Some(Hit::Option(index)) => match self.options().into_iter().nth(index).unwrap() {
                        FilterOption::Block { selection, .. } => {
                            self.picker = Some((index, selection));
                            self.scroll = 0.0;
                        }
                        FilterOption::Toggle { name, value } => {
                            self.filters[self.selected.unwrap()].set_option(
                                name,
                                FilterOption::Toggle {
                                    name,
                                    value: !value,
                                },
                            );
                            self.update_preview(world);
                        }
                        FilterOption::Slider { .. } => {}
                    },
                    Some(Hit::Block(value)) => {
                        let (index, selection) = self.picker.take().unwrap();
                        let name = self.options()[index].name();
                        self.filters[self.selected.unwrap()].set_option(
                            name,
                            FilterOption::Block {
                                name,
                                value,
                                selection,
                            },
                        );
                        self.scroll = 0.0;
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
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve("@editor.generate"),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        if !self.adding && self.picker.is_none() {
            if let Some(tiles) = &self.preview {
                let bounds = self.preview_bounds().unwrap();
                let unit = bounds.width / tiles.width as f32;
                let air = world.block_ref(Blocks::AIR);
                for tile in tiles {
                    let block = if tile.block != air {
                        &tile.block
                    } else if tile.overlay != air {
                        &tile.overlay
                    } else {
                        &tile.floor
                    };
                    list.color = world
                        .environment
                        .minimap_color(tile, block)
                        .map_or(world.resolve_block(block).map_color, |color| {
                            rgba(color as u32)
                        });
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
        for (hit, bounds, label) in self.controls(world) {
            let selected = matches!(hit, Hit::Select(index) if self.selected == Some(index));
            if matches!(
                hit,
                Hit::Back | Hit::Apply | Hit::Randomize | Hit::Edit | Hit::Add
            ) {
                let state = if !self.edit_shown && self.pressed.as_ref() == Some(&hit) {
                    "down"
                } else if !self.edit_shown && bounds.contains(self.pointer[0], self.pointer[1]) {
                    "over"
                } else {
                    "up"
                };
                styles
                    .get("defaultt")
                    .drawable(state)
                    .unwrap()
                    .draw(list, bounds, self.scale, 1.0);
            } else {
                button(
                    list,
                    styles,
                    bounds,
                    self.scale,
                    !self.edit_shown && self.pressed.as_ref() == Some(&hit),
                    selected,
                    !self.edit_shown && bounds.contains(self.pointer[0], self.pointer[1]),
                );
            }
            list.color = WHITE;
            match hit {
                Hit::Back | Hit::Apply | Hit::Randomize | Hit::Edit | Hit::Add => {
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
                        [bounds.x + 24.0 * self.scale, bounds.y + bounds.height / 2.0],
                    );
                    list.text(
                        bundle.resolve(&label),
                        [
                            bounds.x + bounds.width / 2.0 + 12.0 * self.scale,
                            bounds.y + bounds.height / 2.0,
                        ],
                        self.scale,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
                Hit::Remove(_) | Hit::Up(_) | Hit::Down(_) => {
                    let icon = match hit {
                        Hit::Remove(_) => "cancel",
                        Hit::Up(_) => "up",
                        Hit::Down(_) => "down",
                        _ => unreachable!(),
                    };
                    crate::ui::icon_draw::centered(
                        list,
                        icon_code(icon).unwrap(),
                        [
                            bounds.x + bounds.width / 2.0,
                            bounds.y + bounds.height / 2.0,
                        ],
                    );
                }
                Hit::Block(block) => {
                    if let Some(icon) = &world.resolve_block(&block).content.full_icon {
                        list.sprite(
                            &icon.name,
                            bounds.x + bounds.width / 2.0,
                            bounds.y + bounds.height / 2.0,
                            32.0 * self.scale,
                            32.0 * self.scale,
                            0.0,
                        );
                    }
                }
                Hit::Option(index) => {
                    list.text(
                        bundle.resolve(&label),
                        [bounds.x + 8.0 * self.scale, bounds.y + bounds.height / 2.0],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    match self.options().into_iter().nth(index).unwrap() {
                        FilterOption::Slider {
                            value, min, max, ..
                        } => {
                            list.color = rgba(0x454545ff);
                            list.rect(
                                bounds.x + 145.0 * self.scale,
                                bounds.y + 9.0 * self.scale,
                                bounds.width - 155.0 * self.scale,
                                5.0 * self.scale,
                            );
                            list.color = rgba(0xffd37fff);
                            list.rect(
                                bounds.x
                                    + 145.0 * self.scale
                                    + (value - min) / (max - min)
                                        * (bounds.width - 155.0 * self.scale),
                                bounds.y + 6.0 * self.scale,
                                4.0 * self.scale,
                                11.0 * self.scale,
                            );
                            list.text(
                                format!("{value:.2}"),
                                [
                                    bounds.x + bounds.width - 8.0 * self.scale,
                                    bounds.y + 27.0 * self.scale,
                                ],
                                self.scale * 0.8,
                                0.0,
                                align::RIGHT,
                                FontKind::Default,
                            );
                        }
                        FilterOption::Block { value, .. } => {
                            if let Some(icon) = &world.resolve_block(&value).content.full_icon {
                                list.sprite(
                                    &icon.name,
                                    bounds.x + bounds.width - 24.0 * self.scale,
                                    bounds.y + bounds.height / 2.0,
                                    30.0 * self.scale,
                                    30.0 * self.scale,
                                    0.0,
                                );
                            }
                        }
                        FilterOption::Toggle { value, .. } => {
                            crate::ui::icon_draw::centered(
                                list,
                                icon_code(if value { "ok" } else { "cancel" }).unwrap(),
                                [
                                    bounds.x + bounds.width - 24.0 * self.scale,
                                    bounds.y + bounds.height / 2.0,
                                ],
                            );
                        }
                    }
                }
                _ => list.text(
                    bundle.resolve(&label),
                    [
                        bounds.x + bounds.width / 2.0,
                        bounds.y + bounds.height / 2.0,
                    ],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                ),
            }
        }
        if self.edit_shown {
            self.draw_edit(list, bundle, styles);
        }
        list.reset();
    }

    fn draw_edit(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let s = self.scale;
        let bounds = Bounds::new(0.0, 0.0, self.width, self.height);
        let dialog = styles.get("defaultDialog");
        dialog
            .drawable("stageBackground")
            .unwrap()
            .draw(list, bounds, s, 1.0);
        dialog
            .drawable("background")
            .unwrap()
            .draw(list, bounds, s, 1.0);
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve("@editor.export"),
            [self.width / 2.0, self.height - 30.0 * s],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * s,
            self.height - 54.0 * s,
            self.width - 40.0 * s,
            3.0 * s,
        );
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
