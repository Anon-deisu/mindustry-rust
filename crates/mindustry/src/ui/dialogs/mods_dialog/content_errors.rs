// Source: core/src/mindustry/mod/Mods.java (checkWarnings)
// Source: core/src/mindustry/mod/ContentParser.java (makeError)
use super::super::settings_menu_dialog::SettingsScroll as ScrollPane;
use super::{Bounds, Bundle, DialogFrame, DrawList, FontKind, Mods, Styles, UiInput, WHITE, align};
use crate::{
    arc::graphics::Color,
    graphics::Pal,
    ui::{
        element::TextMetrics,
        fonts::{icon_code, icon_font},
        icon_draw,
    },
};

struct Entry {
    heading: Option<String>,
    file: String,
    message: String,
}

pub(super) struct ContentErrors {
    entries: Vec<Entry>,
    detail: Option<usize>,
    pane: Bounds,
    buttons: Vec<(usize, Bounds, bool)>,
    scroll: [ScrollPane; 2],
    height: f32,
}

impl ContentErrors {
    pub(super) fn act_scroll(&mut self, delta: f32) {
        self.scroll[usize::from(self.detail.is_some())].act(delta);
    }

    pub(super) fn new(mods: &Mods) -> Self {
        let mut entries = Vec::new();
        for loaded in mods.mods.iter().filter(|loaded| loaded.enabled()) {
            for (index, error) in loaded.errored_content.iter().enumerate() {
                let file = error.file.file_name().unwrap().to_string_lossy();
                entries.push(Entry {
                    heading: (index == 0).then(|| loaded.name.clone()),
                    file: error
                        .file
                        .file_stem()
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    message: format!("[lightgray]File: {file}[]\n\n{}", error.message),
                });
            }
        }
        Self {
            entries,
            detail: None,
            pane: Bounds::default(),
            buttons: Vec::new(),
            scroll: Default::default(),
            height: 0.0,
        }
    }

    pub(super) fn input(&mut self, event: UiInput, frame: &mut DialogFrame) -> bool {
        let scroll = &mut self.scroll[usize::from(self.detail.is_some())];
        match event {
            UiInput::PointerMoved { x, y } => {
                let previous = frame.pointer;
                frame.pointer = [x, y];
                if scroll.drag(previous, frame.pointer, self.pane, self.height, frame.scale) {
                    frame.pressed = None;
                }
            }
            UiInput::Scroll { amount } => {
                scroll.wheel(amount, self.pane, self.height);
            }
            UiInput::PointerDown => {
                if !scroll.press(frame.pointer, self.pane, self.height, frame.scale) {
                    frame.pressed = frame.hits(self.buttons.iter().copied());
                }
            }
            UiInput::PointerUp => {
                scroll.release();
                let pressed = frame.pressed.take();
                if let Some(id) = frame.hits(self.buttons.iter().copied())
                    && pressed == Some(id)
                {
                    self.buttons.clear();
                    if id == 0 {
                        return self.detail.take().is_none();
                    }
                    self.detail = Some(id - 1);
                    self.scroll[1] = ScrollPane::default();
                }
            }
            // The two plain Dialog instances in checkWarnings have only their
            // explicit OK actions; neither installs closeOnBack.
            _ => {}
        }
        false
    }

    pub(super) fn draw(
        &mut self,
        frame: &DialogFrame,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let s = frame.scale;
        let center = frame.width * 0.5;
        let full = Bounds::new(0.0, 0.0, frame.width, frame.height);
        let dialog = styles.get("defaultDialog");
        for layer in ["stageBackground", "background"] {
            dialog.drawable(layer).unwrap().draw(list, full, s, 1.0);
        }
        self.buttons.clear();
        let width = (frame.width - 30.0 * s).max(1.0);
        let detail = self.detail.is_some();
        let pane_bottom = if detail { 83.0 * s } else { 73.0 * s };
        let mut top = frame.height - 15.0 * s;
        let line = metrics.line_height(FontKind::Default, s);
        if !detail {
            list.color = WHITE;
            list.text(
                bundle.resolve("@error.title"),
                [center, top],
                s,
                0.0,
                align::TOP,
                FontKind::Default,
            );
            top -= line + 6.0 * s;
            list.color = Color::SCARLET;
            let bar = width.min(300.0 * s);
            list.rect(center - bar / 2.0, top, bar, 4.0 * s);
            top -= 2.0 * s;
            list.color = WHITE;
            let text = bundle.resolve("@mod.errors");
            list.text_wrapped(text, [center, top], width, s, align::TOP, FontKind::Default);
            top -= metrics.wrapped_height(text, FontKind::Default, s, width) + 8.0 * s;
        }
        let pane = Bounds::new(15.0 * s, pane_bottom, width, (top - pane_bottom).max(0.0));
        let preferred = self.entries.iter().fold(0.0f32, |width, entry| {
            let file = metrics.width(&entry.file, FontKind::Default, s);
            let header = entry
                .heading
                .as_ref()
                .map_or(0.0, |name| metrics.width(name, FontKind::Default, s));
            width.max(file + (15.0 + 10.0 + 190.0) * s).max(header)
        });
        let layout = |available: f32| {
            let width = if detail {
                available
            } else {
                available.min(preferred)
            };
            let row_width = (width - 15.0 * s).max(1.0);
            let button_width = (190.0 * s).min(row_width * 0.62);
            let label_width = (row_width - button_width - 10.0 * s).max(1.0);
            let total = if let Some(index) = self.detail {
                metrics.wrapped_height(&self.entries[index].message, FontKind::Default, s, width)
            } else {
                self.entries
                    .iter()
                    .map(|entry| {
                        let height =
                            metrics.wrapped_height(&entry.file, FontKind::Default, s, label_width);
                        height.max(50.0 * s)
                            + if entry.heading.is_some() {
                                line + 12.0 * s
                            } else {
                                0.0
                            }
                    })
                    .sum::<f32>()
            };
            (total, width, label_width, button_width)
        };
        let mut sizes = layout(pane.width);
        let available = ScrollPane::content_width(pane, sizes.0, s).max(1.0);
        if available < pane.width {
            sizes = layout(available);
        }
        let (total, content_width, label_width, button_width) = sizes;
        let origin = pane.x + (available - content_width) * 0.5;
        let scroll = &mut self.scroll[usize::from(detail)];
        if self.pane != pane || self.height != total {
            scroll.resize(pane, total);
            self.pane = pane;
            self.height = total;
        }
        top += scroll.offset(pane, total) - (pane.height - total).max(0.0) * 0.5;
        list.push_clip(pane.rect());
        if let Some(index) = self.detail {
            list.color = WHITE;
            list.text_wrapped(
                &self.entries[index].message,
                [pane.x, top],
                content_width,
                s,
                align::TOP | align::LEFT,
                FontKind::Default,
            );
        } else {
            for (index, entry) in self.entries.iter().enumerate() {
                if let Some(heading) = &entry.heading {
                    list.color = Pal::ACCENT;
                    list.text(
                        heading,
                        [origin, top],
                        s,
                        0.0,
                        align::TOP | align::LEFT,
                        FontKind::Default,
                    );
                    top -= line + 8.0 * s;
                    list.rect(origin, top, content_width, 4.0 * s);
                    top -= 4.0 * s;
                }
                let height = metrics
                    .wrapped_height(&entry.file, FontKind::Default, s, label_width)
                    .max(50.0 * s);
                let middle = top - height / 2.0;
                let x = origin + 15.0 * s;
                top -= height;
                list.color = WHITE;
                list.text_wrapped(
                    &entry.file,
                    [x, middle],
                    label_width,
                    s,
                    align::LEFT,
                    FontKind::Default,
                );
                let button = Bounds::new(
                    x + label_width + 10.0 * s,
                    middle - 25.0 * s,
                    button_width,
                    50.0 * s,
                );
                let id = index + 1;
                let bottom = button.y.max(pane.y);
                let visible = (button.y + button.height).min(pane.y + pane.height) - bottom;
                if visible > 0.0 {
                    self.buttons.push((
                        id,
                        Bounds {
                            y: bottom,
                            height: visible,
                            ..button
                        },
                        true,
                    ));
                    draw_button(
                        frame,
                        list,
                        styles,
                        metrics,
                        button,
                        id,
                        "cleart",
                        "downOpen",
                        bundle.resolve("@details"),
                    );
                }
            }
        }
        list.pop_clip();
        scroll.draw(list, styles, pane, total, s);
        let w = width.min(if detail { 240.0 * s } else { 300.0 * s });
        let ok = Bounds::new(
            center - w / 2.0,
            15.0 * s,
            w,
            if detail { 60.0 * s } else { 50.0 * s },
        );
        self.buttons.push((0, ok, true));
        if detail {
            draw_button(
                frame,
                list,
                styles,
                metrics,
                ok,
                0,
                "defaultt",
                "left",
                bundle.resolve("@ok"),
            );
        } else {
            frame.button(list, bundle, styles, 0, ok, "@ok", true);
        }
        list.reset();
    }
}

fn draw_button(
    frame: &DialogFrame,
    list: &mut DrawList,
    styles: &Styles,
    metrics: &impl TextMetrics,
    bounds: Bounds,
    id: usize,
    style: &str,
    icon: &str,
    text: &str,
) {
    let state = if frame.pressed == Some(id) {
        "down"
    } else if bounds.contains(frame.pointer[0], frame.pointer[1]) {
        "over"
    } else {
        "up"
    };
    let s = frame.scale;
    styles
        .get(style)
        .drawable(state)
        .unwrap()
        .draw(list, bounds, s, 1.0);
    let x = bounds.x + (bounds.width - metrics.width(text, FontKind::Default, s) - 36.0 * s) / 2.0;
    let y = bounds.y + bounds.height / 2.0;
    list.color = WHITE;
    icon_draw::centered_font(
        list,
        icon_code(icon).unwrap(),
        icon_font(icon),
        [x + 14.0 * s, y],
    );
    list.text(
        text,
        [x + 36.0 * s, y],
        s,
        0.0,
        align::LEFT,
        FontKind::Default,
    );
}
