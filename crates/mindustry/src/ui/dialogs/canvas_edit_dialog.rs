// Source: core/src/mindustry/ui/dialogs/CanvasEditDialog.java
// Source: Arc/arc-core/src/arc/graphics/Pixmap.java (nearest-neighbor import)
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Mathf, geom::Geometry},
    },
    core::World,
    entities::UnitWorld,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
        unit_icons::blend,
    },
    io::type_io::Object,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE},
        file_chooser::{FileChooser, FileChooserRequest},
        fonts::icon_code,
        fragments::menu_fragment::MenuPlatform,
        grid_image::GridImage,
        menu_builder::MenuAssetSource,
    },
    world::{
        BuildingRef, Definition,
        blocks::logic::{
            canvas_block::{CanvasBlock, CanvasBuild, CanvasPixmap},
            runtime::{LogicDefinition, LogicState},
        },
    },
};
use std::{
    cell::{Cell, Ref, RefCell},
    rc::Rc,
};

pub const REFRESH_TIME: f32 = 120.0;

#[derive(Clone, Debug, PartialEq)]
pub enum CanvasEditAction {
    Save { close: bool },
    Import,
    Export,
}

#[derive(Clone, Debug)]
pub struct CanvasFileSession {
    pub target: BuildingRef,
    pub id: u64,
    definition: Definition<LogicDefinition>,
    image: Rc<RefCell<Option<CanvasPixmap>>>,
    modified: Rc<Cell<bool>>,
}

#[derive(Clone, Copy, Debug)]
pub struct CanvasImageDisposed;
impl std::fmt::Display for CanvasImageDisposed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Canvas editor pixmap has been disposed")
    }
}
impl std::error::Error for CanvasImageDisposed {}
impl CanvasFileSession {
    pub fn pixmap(&self) -> Result<Ref<'_, CanvasPixmap>, CanvasImageDisposed> {
        Ref::filter_map(self.image.borrow(), Option::as_ref).map_err(|_| CanvasImageDisposed)
    }
    pub fn import_pixmap(&self, source: CanvasPixmap) -> Result<(), CanvasImageDisposed> {
        let mut image = self.image.borrow_mut();
        let pixmap = image.as_mut().ok_or(CanvasImageDisposed)?;
        import_pixmap_into(&canvas_definition(&self.definition), pixmap, source);
        self.modified.set(true);
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Import,
    Export,
    Grid,
    Fill,
    Color(usize),
    Image,
}

#[derive(Default)]
struct CanvasLayout {
    window: Bounds,
    pane: Bounds,
    image: Bounds,
    buttons: [Bounds; 3],
    palette: Bounds,
    tools: [Bounds; 2],
    footer: [Bounds; 3],
}

impl CanvasLayout {
    fn new(
        viewport: [f32; 2],
        scale: f32,
        platform: MenuPlatform,
        assets: &impl MenuAssetSource,
        colors: usize,
    ) -> Self {
        let [width, height] = viewport;
        let window = Bounds::new(
            platform.margin_left,
            platform.margin_bottom,
            width - platform.margin_left - platform.margin_right,
            height - platform.margin_top - platform.margin_bottom,
        );
        let padding = |name| assets.drawable_padding(name).map(|v| v * scale);
        let [left, right, top, bottom] = padding("window-empty");
        let center = window.x + (window.width + left - right) / 2.0;
        let gap = 6.0 * scale; // Dialog, cont and buttons each use pad(3).
        let bottom = window.y + bottom;
        let footer_height = 64.0 * scale + 2.0 * gap;
        let middle = (bottom + footer_height + window.y + window.height - top) / 2.0;
        // addCloseButton(160) changes buttons.defaults before all three cells
        // are created; the later defaults(150) cannot resize existing cells.
        let footer = std::array::from_fn(|i| {
            Bounds::new(
                center - 80.0 * scale + (i as f32 - 1.0) * (160.0 * scale + gap),
                bottom + gap,
                160.0 * scale,
                64.0 * scale,
            )
        });
        let size = if platform.mobile && width > height {
            290.0_f32.min(height / scale - 75.0 / scale)
        } else {
            480.0
        } * scale;
        let cell = 44.0 * scale;
        let palette_width = colors.min(8) as f32 * cell;
        let palette_height = colors.div_ceil(8) as f32 * cell;
        let [pl, pr, pt, pb] = padding("pane");
        let [bl, br, bt, bb] = padding("button");
        let pane = Bounds::new(
            center - (size + pl + pr) / 2.0,
            middle + (palette_height + bt + bb + gap - size - pt - pb) / 2.0,
            size + pl + pr,
            size + pt + pb,
        );
        let image = Bounds::new(pane.x + pl, pane.y + pb, size, size);
        let y = pane.y - gap - (palette_height + bt + bb) / 2.0;
        let palette_panel_width = palette_width + bl + br;
        let tool_width = cell + bl + br;
        // Table distributes the extra width of the spanning pane equally
        // between its three columns; each inner Table keeps its preferred size.
        let extra = (pane.width - palette_panel_width - 2.0 * (tool_width + gap)).max(0.0) / 3.0;
        let offset = (palette_panel_width + tool_width) / 2.0 + gap + extra;
        let buttons = std::array::from_fn(|i| {
            let (w, h) = if i == 1 {
                (palette_panel_width, palette_height + bt + bb)
            } else {
                (tool_width, cell + bt + bb)
            };
            Bounds::new(
                center + (i as f32 - 1.0) * offset - w / 2.0,
                y - h / 2.0,
                w,
                h,
            )
        });
        let palette = Bounds::new(
            buttons[1].x + bl,
            buttons[1].y + bb,
            palette_width,
            palette_height,
        );
        let tools = [buttons[0], buttons[2]].map(|b| Bounds::new(b.x + bl, b.y + bb, cell, cell));
        Self {
            window,
            pane,
            image,
            buttons,
            palette,
            tools,
            footer,
        }
    }
}

pub struct CanvasEditDialog {
    pub shown: bool,
    pub building: Option<EntityId>,
    pub current_color: u32,
    pub fill: bool,
    pub grid: bool,
    pub mobile: bool,
    modified: Rc<Cell<bool>>,
    target_ref: Option<BuildingRef>,
    session_id: u64,
    definition: Option<Definition<LogicDefinition>>,
    pixmap: Rc<RefCell<Option<CanvasPixmap>>>,
    elapsed: f32,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    last_pixel: Option<(i32, i32)>,
    layout: CanvasLayout,
}
impl Default for CanvasEditDialog {
    fn default() -> Self {
        Self {
            shown: false,
            building: None,
            current_color: 0,
            fill: false,
            grid: true,
            modified: Rc::new(Cell::new(false)),
            mobile: false,
            target_ref: None,
            session_id: 0,
            definition: None,
            pixmap: Rc::new(RefCell::new(None)),
            elapsed: 0.0,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            last_pixel: None,
            layout: CanvasLayout::default(),
        }
    }
}
impl CanvasEditDialog {
    pub fn show_world(
        &mut self,
        reference: BuildingRef,
        world: &World,
        units: &UnitWorld,
        assets: &impl MenuAssetSource,
        platform: MenuPlatform,
    ) {
        let building = world.resolve_building_ref(units, &reference, None);
        let definition = world.processors.definitions[&building.block.object_id()].clone();
        let LogicState::Canvas(canvas) =
            super::building_view::logic_state(world, units, &reference)
        else {
            unreachable!()
        };
        self.mobile = platform.mobile;
        self.layout = CanvasLayout::new(
            [self.width, self.height],
            self.scale,
            platform,
            assets,
            canvas_definition(&definition).palette.len(),
        );
        self.show(building.id, definition, canvas);
        self.target_ref = Some(building.reference.clone());
    }
    fn show(
        &mut self,
        building: EntityId,
        definition: Definition<LogicDefinition>,
        canvas: &CanvasBuild,
    ) {
        let (pixmap, initial_color) = {
            let config = canvas_definition(&definition);
            let mut pixmap = CanvasPixmap::new(config.canvas_size, config.canvas_size);
            config.make_pixmap(&canvas.data, &mut pixmap);
            (pixmap, config.palette[0])
        };
        self.definition = Some(definition);
        self.pixmap = Rc::new(RefCell::new(Some(pixmap)));
        self.modified = Rc::new(Cell::new(false));
        self.session_id += 1;
        self.building = Some(building);
        self.current_color = initial_color;
        self.fill = false;
        self.grid = true;
        self.elapsed = 0.0;
        self.last_pixel = None;
        self.pressed = None;
        self.shown = true;
    }
    pub fn building_id(&self) -> EntityId {
        self.target_ref.as_ref().unwrap().current_id()
    }
    pub fn target(&self) -> &BuildingRef {
        self.target_ref.as_ref().unwrap()
    }
    pub fn session_id(&self) -> u64 {
        self.session_id
    }
    /// File chooser callbacks retain this exact image/modified pair, matching
    /// the source closure's dialog capture even when another dialog is opened.
    pub fn file_session(&self) -> CanvasFileSession {
        CanvasFileSession {
            target: self.target().clone(),
            id: self.session_id,
            definition: self.definition.as_ref().unwrap().clone(),
            image: self.pixmap.clone(),
            modified: self.modified.clone(),
        }
    }
    pub fn valid(&self, world: &World, units: &UnitWorld) -> bool {
        let building = world.resolve_building_ref(units, self.target(), None);
        world.building_is_valid(building)
    }
    /// Dialog.hide changes visibility before its hidden callback saves. The
    /// source callback only disposes the image after save returns normally.
    pub fn begin_hidden(&mut self) {
        self.shown = false;
        self.pressed = None;
        self.last_pixel = None;
    }
    /// Upstream hides and saves the dialog on a viewport resize.
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) -> Option<CanvasEditAction> {
        let changed = self.width != width || self.height != height || self.scale != scale;
        self.width = width;
        self.height = height;
        self.scale = scale;
        (changed && self.shown).then_some(CanvasEditAction::Save { close: true })
    }
    pub fn pixmap(&self) -> Ref<'_, CanvasPixmap> {
        Ref::map(self.pixmap.borrow(), |image| image.as_ref().unwrap())
    }
    pub fn pending_configuration_ref(&self, world: &World, units: &UnitWorld) -> Option<Object> {
        let LogicState::Canvas(canvas) =
            super::building_view::logic_state(world, units, self.target())
        else {
            unreachable!("Canvas dialog retains its CanvasBuild")
        };
        self.pending_configuration(canvas)
    }
    pub fn pending_configuration(&self, canvas: &CanvasBuild) -> Option<Object> {
        self.modified.get().then(|| {
            Object::Bytes(canvas.pack_pixmap(
                &canvas_definition(self.definition.as_ref().unwrap()),
                &self.pixmap(),
            ))
        })
    }
    pub fn saved(&mut self, close: bool) {
        self.modified.set(false);
        if close {
            self.shown = false;
            self.pressed = None;
            self.last_pixel = None;
            *self.pixmap.borrow_mut() = None;
            self.definition = None;
            self.building = None;
            self.target_ref = None;
        }
    }
    pub fn update(&mut self, delta_ticks: f32, valid: bool) -> Option<CanvasEditAction> {
        if !valid {
            self.saved(true);
            return None;
        }
        self.elapsed += delta_ticks;
        if self.elapsed >= REFRESH_TIME {
            self.elapsed = 0.0;
            if self.modified.get() {
                return Some(CanvasEditAction::Save { close: false });
            }
        }
        None
    }
    pub fn import_request(bundle: &Bundle) -> Result<FileChooserRequest, String> {
        FileChooser::open(["png", "jpeg"]).submit(bundle)
    }
    pub fn export_request(bundle: &Bundle) -> Result<FileChooserRequest, String> {
        FileChooser::export_request("canvas", "png", bundle)
    }
    pub fn find_closest(&self, color: u32) -> u32 {
        find_closest(&canvas_definition(self.definition.as_ref().unwrap()), color)
    }
    /// The platform decodes PNG/JPEG into the canonical top-left RGBA pixmap.
    /// Fitting, palette quantization, and alpha handling are the source editor's.
    pub fn import_pixmap(&mut self, source: CanvasPixmap) {
        import_pixmap_into(
            &canvas_definition(self.definition.as_ref().unwrap()),
            self.pixmap.borrow_mut().as_mut().unwrap(),
            source,
        );
        self.modified.set(true);
    }
    pub fn draw_pixel(&mut self, x: i32, y: i32) {
        let mut image = self.pixmap.borrow_mut();
        let image = image.as_mut().unwrap();
        if x >= 0
            && y >= 0
            && x < image.width
            && y < image.height
            && image.get(x, y) != self.current_color
        {
            image.set(x, y, self.current_color);
            self.modified.set(true);
        }
    }
    pub fn draw_line(&mut self, from: (i32, i32), to: (i32, i32)) {
        Geometry::raycast(from.0, from.1, to.0, to.1, |x, y| {
            self.draw_pixel(x, y);
            false
        });
    }
    pub fn flood_fill(&mut self, x: i32, y: i32) {
        let image = self.pixmap();
        if x < 0 || y < 0 || x >= image.width || y >= image.height {
            return;
        }
        let destination = image.get(x, y);
        drop(image);
        if destination == self.current_color {
            return;
        }
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            self.draw_pixel(x, y);
            for direction in Geometry::D4 {
                let nx = x + direction.x;
                let ny = y + direction.y;
                let image = self.pixmap();
                if nx >= 0
                    && ny >= 0
                    && nx < image.width
                    && ny < image.height
                    && image.get(nx, ny) == destination
                {
                    stack.push((nx, ny));
                }
            }
        }
    }
    pub fn pick_pixel(&mut self, x: i32, y: i32) {
        let color = self.pixmap().get(x, y);
        self.current_color = color;
    }
    fn palette_bounds(&self, index: usize) -> Bounds {
        let palette = self.layout.palette;
        Bounds::new(
            palette.x + (index % 8) as f32 * 44.0 * self.scale,
            palette.y + palette.height - (index / 8 + 1) as f32 * 44.0 * self.scale,
            44.0 * self.scale,
            44.0 * self.scale,
        )
    }
    fn pixel_at_pointer(&self) -> (i32, i32) {
        let bounds = self.layout.image;
        let image = self.pixmap();
        (
            ((self.pointer[0] - bounds.x) / (bounds.width / image.width as f32)) as i32,
            image.height
                - 1
                - ((self.pointer[1] - bounds.y) / (bounds.height / image.height as f32)) as i32,
        )
    }
    fn hit(&self) -> Option<Hit> {
        let has = |bounds: Bounds| bounds.contains(self.pointer[0], self.pointer[1]);
        for (index, hit) in [Hit::Back, Hit::Import, Hit::Export]
            .into_iter()
            .enumerate()
        {
            if has(self.layout.footer[index]) {
                return Some(hit);
            }
        }
        if has(self.layout.tools[0]) {
            return Some(Hit::Grid);
        }
        if has(self.layout.tools[1]) {
            return Some(Hit::Fill);
        }
        for index in 0..canvas_definition(self.definition.as_ref().unwrap())
            .palette
            .len()
        {
            if has(self.palette_bounds(index)) {
                return Some(Hit::Color(index));
            }
        }
        has(self.layout.image).then_some(Hit::Image)
    }
    pub fn input(&mut self, event: UiInput) -> Option<CanvasEditAction> {
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if let Some(previous) = self.last_pixel {
                    let next = self.pixel_at_pointer();
                    self.draw_line(previous, next);
                    self.last_pixel = Some(next);
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                if self.pressed == Some(Hit::Image) {
                    let (x, y) = self.pixel_at_pointer();
                    if self.fill {
                        self.flood_fill(x, y);
                    } else {
                        self.draw_pixel(x, y);
                        self.last_pixel = Some((x, y));
                    }
                }
            }
            UiInput::PointerMiddleDown => {
                if self.hit() == Some(Hit::Image) {
                    let (x, y) = self.pixel_at_pointer();
                    self.pick_pixel(x, y);
                }
            }
            UiInput::PointerUp => {
                self.last_pixel = None;
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(Hit::Back) => return Some(CanvasEditAction::Save { close: true }),
                        Some(Hit::Import) => return Some(CanvasEditAction::Import),
                        Some(Hit::Export) => return Some(CanvasEditAction::Export),
                        Some(Hit::Grid) => self.grid = !self.grid,
                        Some(Hit::Fill) => self.fill = !self.fill,
                        Some(Hit::Color(index)) => {
                            self.current_color =
                                canvas_definition(self.definition.as_ref().unwrap()).palette[index]
                        }
                        _ => {}
                    }
                }
            }
            UiInput::KeyEscape => return Some(CanvasEditAction::Save { close: true }),
            _ => {}
        }
        None
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        assets: &impl MenuAssetSource,
    ) {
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
        styles
            .get("defaultDialog")
            .drawable("background")
            .unwrap()
            .draw(list, self.layout.window, self.scale, 1.0);
        let image = self.pixmap();
        let bounds = self.layout.image;
        list.color = WHITE;
        list.nine_patch("pane", self.layout.pane.rect(), self.scale);
        let step_x = bounds.width / image.width as f32;
        let step_y = bounds.height / image.height as f32;
        for y in 0..image.height {
            for x in 0..image.width {
                list.color = Color::rgba8888(image.get(x, y));
                list.rect(
                    bounds.x + x as f32 * step_x,
                    bounds.y + (image.height - 1 - y) as f32 * step_y,
                    step_x,
                    step_y,
                );
            }
        }
        list.color = WHITE;
        if self.grid {
            GridImage::new(image.width, image.height).draw(list, bounds);
        }
        if !self.mobile && bounds.contains(self.pointer[0], self.pointer[1]) {
            let x = Mathf::round_step(self.pointer[0] - bounds.x, step_x) + bounds.x;
            let y = Mathf::round_step(self.pointer[1] - bounds.y, step_y) + bounds.y;
            list.color = Pal::ACCENT;
            let stroke = 6.0 * self.scale;
            let space = stroke - 1.0;
            let (x, y, w, h) = (
                x - space,
                y - space,
                step_x + 2.0 * space,
                step_y + 2.0 * space,
            );
            list.rect(x, y, w, stroke);
            list.rect(x, y + h, w, -stroke);
            list.rect(x + w, y, -stroke, h);
            list.rect(x, y, stroke, h);
        }
        list.color = WHITE;
        for panel in self.layout.buttons {
            list.nine_patch("button", panel.rect(), self.scale);
        }
        let hover = self.hit();
        let state = |hit, checked| {
            if self.pressed == Some(hit) && hover == Some(hit) {
                "down"
            } else if checked {
                "checked"
            } else if hover == Some(hit) {
                "over"
            } else {
                "up"
            }
        };
        for (index, color) in canvas_definition(self.definition.as_ref().unwrap())
            .palette
            .iter()
            .copied()
            .enumerate()
        {
            let bounds = self.palette_bounds(index);
            styles
                .get("squareTogglei")
                .drawable(state(Hit::Color(index), color == self.current_color))
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = Color::rgba8888(color);
            list.rect(
                bounds.x + 7.0 * self.scale,
                bounds.y + 7.0 * self.scale,
                30.0 * self.scale,
                30.0 * self.scale,
            );
        }
        for (index, (hit, icon, checked)) in [
            (Hit::Grid, "grid", self.grid),
            (Hit::Fill, "fill", self.fill),
        ]
        .into_iter()
        .enumerate()
        {
            let bounds = self.layout.tools[index];
            styles
                .get("clearNoneTogglei")
                .drawable(state(hit, checked))
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [
                    bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height / 2.0,
                ],
            );
        }
        for (index, (hit, label, icon)) in [
            (Hit::Back, "@back", "left"),
            (Hit::Import, "@import", "image"),
            (Hit::Export, "@export", "export"),
        ]
        .into_iter()
        .enumerate()
        {
            let bounds = self.layout.footer[index];
            styles
                .get("defaultt")
                .drawable(state(hit, false))
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            let glyph = icon_code(icon).unwrap();
            let image_width = assets.glyph_min_size(glyph, FontKind::Icon);
            let [left, right, top, bottom] = assets
                .drawable_padding("button")
                .map(|value| value * self.scale);
            let y = bounds.y + (bounds.height + bottom - top) / 2.0;
            crate::ui::icon_draw::centered(list, glyph, [bounds.x + left + image_width / 2.0, y]);
            let width = bounds.width - left - right - image_width;
            list.text_wrapped(
                bundle.resolve(label),
                [bounds.x + left + image_width + width / 2.0, y],
                width,
                self.scale,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}

fn canvas_definition(definition: &Definition<LogicDefinition>) -> Ref<'_, CanvasBlock> {
    Ref::map(definition.borrow(), |definition| match definition {
        LogicDefinition::Canvas(canvas) => canvas,
        _ => unreachable!("Canvas dialog retains its original CanvasBlock definition"),
    })
}

fn find_closest(definition: &CanvasBlock, mut color: u32) -> u32 {
    let palette = &definition.palette;
    if color & 0xff < 255 {
        // Preserve Pixmap.blend's argument order used by CanvasEditDialog.
        color = u32::from_be_bytes(blend(palette[0].to_be_bytes(), color.to_be_bytes()));
    }
    let source = Color::rgba8888(color);
    let mut nearest = 0;
    let mut distance = 100.0;
    for (index, candidate) in palette.iter().copied().enumerate() {
        if candidate == color {
            return color;
        }
        let next = source.dst(Color::rgba8888(candidate));
        if next < distance {
            distance = next;
            nearest = index;
        }
    }
    palette[nearest]
}

fn import_pixmap_into(definition: &CanvasBlock, pixmap: &mut CanvasPixmap, source: CanvasPixmap) {
    let size = pixmap.width;
    let image = if source.width == size && source.height == size {
        source
    } else {
        let mut destination = CanvasPixmap::new(size, size);
        let (width, height) = if source.width > size || source.height > size {
            let ratio = source.width.max(source.height) as f32 / size as f32;
            (
                (source.width as f32 / ratio) as i32,
                (source.height as f32 / ratio) as i32,
            )
        } else {
            (source.width, source.height)
        };
        let dx = (size - width) / 2;
        let dy = (size - height) / 2;
        if width != 0 && height != 0 {
            let xratio = (source.width << 16) / width + 1;
            let yratio = (source.height << 16) / height + 1;
            for y in 0..height {
                for x in 0..width {
                    destination.set(
                        dx + x,
                        dy + y,
                        source.get((x * xratio) >> 16, (y * yratio) >> 16),
                    );
                }
            }
        }
        destination
    };
    for y in 0..size {
        for x in 0..size {
            pixmap.set(x, y, find_closest(definition, image.get(x, y)));
        }
    }
}
