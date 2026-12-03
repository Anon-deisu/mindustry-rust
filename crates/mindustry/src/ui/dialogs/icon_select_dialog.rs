// Source: core/src/mindustry/ui/dialogs/IconSelectDialog.java
// Source: core/src/mindustry/Vars.java (accessibleIcons/defaultContentIcons)
use super::{database_context::DatabaseContext, network_widgets::DialogFrame};
use crate::{
    ctype::{ContentKey, ContentType},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE},
        fonts::{ContentIcons, icon_code},
    },
};

use super::schematic_tags::ACCESSIBLE_ICONS;

pub const DEFAULT_CONTENT_ICONS: &[ContentType] = &[
    ContentType::Item,
    ContentType::Liquid,
    ContentType::Block,
    ContentType::Unit,
    ContentType::Status,
];

#[derive(Clone, Copy)]
enum Icon {
    Empty,
    Regular(&'static str),
    Content(ContentKey),
}
struct Cell {
    icon: Icon,
    column: usize,
    top: f32,
}

/// The listener receives the original Unicode integer, including zero for Icon.none.
/// Definitions and textures remain in the caller's canonical content owners.
pub struct IconSelectDialog {
    pub shown: bool,
    pub allow_locked: bool,
    frame: DialogFrame,
    cells: Vec<Cell>,
    separators: Vec<f32>,
    content_height: f32,
    scroll: f32,
    columns: usize,
    rebuild_pending: bool,
    consumer: Option<Box<dyn FnMut(i32)>>,
}
impl Default for IconSelectDialog {
    fn default() -> Self {
        Self::new(true)
    }
}
impl IconSelectDialog {
    pub fn new(allow_locked: bool) -> Self {
        Self {
            shown: false,
            allow_locked,
            frame: DialogFrame::default(),
            cells: Vec::new(),
            separators: Vec::new(),
            content_height: 0.0,
            scroll: 0.0,
            columns: 1,
            rebuild_pending: true,
            consumer: None,
        }
    }
    pub fn show(&mut self, listener: impl FnMut(i32) + 'static, context: &DatabaseContext<'_>) {
        self.consumer = Some(Box::new(listener));
        self.shown = true;
        self.frame.pressed = None;
        self.rebuild(context);
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.frame.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.rebuild_pending = true;
    }
    fn rebuild(&mut self, context: &DatabaseContext<'_>) {
        self.columns =
            ((self.frame.width / (52.0 * self.frame.scale)).min(20.0) as i32).max(1) as usize;
        self.cells.clear();
        self.separators.clear();
        let mut top = 0.0;
        let mut column = 0;
        self.cells.push(Cell {
            icon: Icon::Empty,
            column,
            top,
        });
        // Java inserts Icon.none before the loop, without a row() at cols == 1.
        column += 1;
        let mut i = 1;
        for &name in ACCESSIBLE_ICONS {
            self.cells.push(Cell {
                icon: Icon::Regular(name),
                column,
                top,
            });
            column += 1;
            i += 1;
            if i % self.columns == 0 {
                top += 48.0;
                column = 0;
            }
        }
        for &content_type in DEFAULT_CONTENT_ICONS {
            if column != 0 {
                top += 48.0;
            }
            self.separators.push(top);
            top += 3.0;
            column = 0;
            for id in 0..context.registry.count(content_type) {
                let key = ContentKey {
                    content_type,
                    id: id as crate::ContentId,
                };
                if !context.hidden(key)
                    && (self.allow_locked
                        || context.content(key).unlocked_rules(
                            context.logic.network_client,
                            &context.logic.state.rules.researched,
                        ))
                {
                    self.cells.push(Cell {
                        icon: Icon::Content(key),
                        column,
                        top,
                    });
                    column += 1;
                    if column % self.columns == 0 {
                        top += 48.0;
                        column = 0;
                    }
                }
            }
        }
        if column != 0 {
            top += 48.0;
        }
        self.content_height = top * self.frame.scale;
        self.rebuild_pending = false;
        self.clamp_scroll();
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            0.0,
            80.0 * self.frame.scale,
            self.frame.width,
            self.frame.height - 80.0 * self.frame.scale,
        )
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            (self.frame.width - 210.0 * self.frame.scale) / 2.0,
            8.0 * self.frame.scale,
            210.0 * self.frame.scale,
            64.0 * self.frame.scale,
        )
    }
    fn clamp_scroll(&mut self) {
        // ScrollPane constrains the scroll amount to its content range.
        self.scroll = self
            .scroll
            .clamp(0.0, (self.content_height - self.pane().height).max(0.0));
    }
    fn grid_width(&self) -> f32 {
        let occupied = self.cells.iter().map(|cell| cell.column + 1).max().unwrap();
        (occupied.max(self.columns) as f32 * 48.0 + 19.0) * self.frame.scale
    }
    fn cell_bounds(&self, cell: &Cell) -> Bounds {
        let pane = self.pane();
        let top = pane.y + pane.height - (pane.height - self.content_height).max(0.0) / 2.0;
        Bounds::new(
            (self.frame.width - self.grid_width()) / 2.0
                + cell.column as f32 * 48.0 * self.frame.scale,
            top - (cell.top + 48.0) * self.frame.scale + self.scroll,
            48.0 * self.frame.scale,
            48.0 * self.frame.scale,
        )
    }
    fn hit(&self) -> Option<usize> {
        let [x, y] = self.frame.pointer;
        if self.back().contains(x, y) {
            return Some(self.cells.len());
        }
        if self.pane().contains(x, y) {
            return self
                .cells
                .iter()
                .position(|cell| self.cell_bounds(cell).contains(x, y));
        }
        None
    }
    pub fn input(&mut self, event: UiInput, context: &DatabaseContext<'_>, icons: &ContentIcons) {
        if self.rebuild_pending {
            self.rebuild(context);
        }
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => self.frame.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if pressed == self.hit() {
                    if let Some(index) = pressed {
                        if index == self.cells.len() {
                            self.hide();
                        } else {
                            let value = match self.cells[index].icon {
                                Icon::Empty => 0,
                                Icon::Regular(name) => icon_code(name).unwrap() as i32,
                                // Fonts.getUnicode explicitly returns 0 for an unmapped content name.
                                Icon::Content(key) => icons
                                    .unicode(&context.content(key).name)
                                    .map_or(0, |c| c as i32),
                            };
                            self.hide();
                            self.consumer.as_mut().unwrap()(value);
                        }
                    }
                }
            }
            UiInput::Scroll { amount } => {
                self.scroll += amount * 40.0 * self.frame.scale;
                self.clamp_scroll();
            }
            UiInput::KeyEscape => self.hide(),
            _ => {}
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        context: &DatabaseContext<'_>,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        if self.rebuild_pending {
            self.rebuild(context);
        }
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                self.frame.scale,
                1.0,
            );
        list.color = WHITE;
        list.nine_patch(
            "window-empty",
            Bounds::new(0.0, 0.0, self.frame.width, self.frame.height).rect(),
            self.frame.scale,
        );
        let pane = self.pane();
        list.push_clip(pane.rect());
        let top = pane.y + pane.height - (pane.height - self.content_height).max(0.0) / 2.0;
        for &offset in &self.separators {
            list.color = Pal::ACCENT;
            list.rect(
                (self.frame.width - self.grid_width()) / 2.0,
                top - (offset + 3.0) * self.frame.scale + self.scroll,
                self.grid_width() - 19.0 * self.frame.scale,
                3.0 * self.frame.scale,
            );
        }
        for (index, cell) in self.cells.iter().enumerate() {
            let b = self.cell_bounds(cell);
            let state = if self.frame.pressed == Some(index) {
                "down"
            } else if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                "over"
            } else {
                "up"
            };
            if let Some(background) = styles.get("flati").drawable(state) {
                background.draw(list, b, self.frame.scale, 1.0);
            }
            list.color = WHITE;
            match cell.icon {
                Icon::Empty | Icon::Regular(_) => {
                    let name = match cell.icon {
                        Icon::Empty => "none",
                        Icon::Regular(name) => name,
                        _ => unreachable!(),
                    };
                    list.text(
                        icon_code(name).unwrap().to_string(),
                        [b.x + b.width / 2.0, b.y + b.height / 2.0],
                        self.frame.scale,
                        0.0,
                        align::CENTER,
                        FontKind::Icon,
                    );
                }
                Icon::Content(key) => {
                    let region = context.content(key).ui_icon.as_ref().unwrap();
                    let fit = (32.0 * self.frame.scale / region.width)
                        .min(32.0 * self.frame.scale / region.height);
                    list.sprite(
                        &region.name,
                        b.x + b.width / 2.0,
                        b.y + b.height / 2.0,
                        region.width * fit,
                        region.height * fit,
                        0.0,
                    );
                }
            }
        }
        list.pop_clip();
        self.frame.button(
            list,
            bundle,
            styles,
            self.cells.len(),
            self.back(),
            "@back",
            true,
        );
        list.color = WHITE;
        list.text(
            icon_code("left").unwrap().to_string(),
            [
                self.back().x + 32.0 * self.frame.scale,
                self.back().y + self.back().height / 2.0,
            ],
            self.frame.scale,
            0.0,
            align::CENTER,
            FontKind::Icon,
        );
        list.reset();
    }
}
