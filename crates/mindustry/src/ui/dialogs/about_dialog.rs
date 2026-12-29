// Source: core/src/mindustry/ui/dialogs/AboutDialog.java
use super::settings_menu_dialog::SettingsScroll as ScrollPane;
use crate::graphics::draw::{DrawList, FontKind, align};
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
    links::{LinkEntry, links},
};

pub struct AboutDialog {
    pub shown: bool,
    pub credits_shown: bool,
    pub contributors: Vec<String>,
    pub ios: bool,
    pub steam: bool,
    links: Vec<LinkEntry>,
    width: f32,
    height: f32,
    scale: f32,
    scroll: ScrollPane,
    credits_scroll: ScrollPane,
    pointer: [f32; 2],
    pressed: Option<usize>,
}

impl AboutDialog {
    pub fn new(bundle: &Bundle) -> Self {
        Self {
            shown: false,
            credits_shown: false,
            contributors: Vec::new(),
            ios: false,
            steam: false,
            links: links(bundle),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: ScrollPane::default(),
            credits_scroll: ScrollPane::default(),
            pointer: [0.0, 0.0],
            pressed: None,
        }
    }
    pub fn set_contributors(&mut self, text: &str) {
        self.contributors = text.lines().map(str::to_owned).collect();
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.credits_shown = false;
        self.scroll = ScrollPane::default();
        self.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.scroll = ScrollPane::default();
        self.credits_scroll = ScrollPane::default();
        self.pressed = None;
    }
    fn entries(&self) -> impl Iterator<Item = &LinkEntry> {
        self.links.iter().filter(|link| {
            !(self.ios || self.steam)
                || !["google-play", "itch.io", "dev-builds", "f-droid"].contains(&link.name)
        })
    }
    fn pane(&self) -> Bounds {
        let s = self.scale;
        Bounds::new(
            6.0 * s,
            82.0 * s,
            self.width - 12.0 * s,
            self.height - (if self.credits_shown { 292.0 } else { 154.0 }) * s,
        )
    }
    fn content_height(&self) -> f32 {
        if self.credits_shown {
            self.contributors.len().div_ceil(3) as f32 * 30.0 * self.scale
        } else {
            self.entries().count() as f32 * (self.row_height() + 5.0 * self.scale)
        }
    }
    fn content_bounds(&self, pane: Bounds, height: f32) -> Bounds {
        let available = ScrollPane::content_width(pane, height, self.scale);
        let width = (if self.height > self.width {
            400.0
        } else {
            600.0
        }) * self.scale;
        let width = width.min(available);
        Bounds::new(
            pane.x + (available - width) / 2.0,
            pane.y,
            width,
            pane.height,
        )
    }
    fn link_bounds(&self, index: usize, rows: Bounds, height: f32) -> (Bounds, Bounds) {
        let h = self.row_height();
        let top = rows.y + rows.height - (rows.height - height).max(0.0) / 2.0
            + self.scroll.offset(rows, height);
        let y = top - (index + 1) as f32 * (h + 5.0 * self.scale);
        let button_width = h - 5.0 * self.scale;
        (
            Bounds::new(rows.x, y, rows.width, h),
            Bounds::new(rows.x + rows.width - button_width, y, button_width, h),
        )
    }
    fn row_height(&self) -> f32 {
        (if self.height > self.width { 90.0 } else { 80.0 }) * self.scale
    }
    fn back_bounds(&self) -> Bounds {
        let x = if self.credits_shown {
            (self.width - 210.0 * self.scale) / 2.0
        } else {
            self.width / 2.0 - 208.0 * self.scale
        };
        Bounds::new(x, 8.0 * self.scale, 210.0 * self.scale, 64.0 * self.scale)
    }
    fn credits_bounds(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 + 8.0 * self.scale,
            8.0 * self.scale,
            200.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<usize> {
        let [x, y] = self.pointer;
        if self.back_bounds().contains(x, y) {
            return Some(usize::MAX);
        }
        if !self.credits_shown && self.credits_bounds().contains(x, y) {
            return Some(usize::MAX - 1);
        }
        if self.credits_shown {
            return None;
        }
        let pane = self.pane();
        let height = self.content_height();
        let rows = self.content_bounds(pane, height);
        if pane.contains(x, y) {
            for (index, _) in self.entries().enumerate() {
                let (_, button) = self.link_bounds(index, rows, height);
                if button.contains(x, y) {
                    return Some(index);
                }
            }
        }
        None
    }
    fn back(&mut self) {
        self.pressed = None;
        self.credits_scroll.release();
        self.scroll.release();
        if self.credits_shown {
            self.credits_shown = false;
        } else {
            self.shown = false;
        }
    }
    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
        let pane = self.pane();
        let height = self.content_height();
        let scroll = if self.credits_shown {
            &mut self.credits_scroll
        } else {
            &mut self.scroll
        };
        match event {
            UiInput::PointerMoved { x, y } => {
                if scroll.drag(self.pointer, [x, y], pane, height, self.scale) {
                    self.pressed = None;
                }
                self.pointer = [x, y];
            }
            UiInput::KeyEscape => self.back(),
            UiInput::Scroll { amount } => scroll.wheel(amount, pane, height),
            UiInput::PointerDown => {
                self.pressed = if scroll.press(self.pointer, pane, height, self.scale) {
                    None
                } else {
                    self.hit()
                };
            }
            UiInput::PointerUp => {
                scroll.release();
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(usize::MAX) => self.back(),
                        Some(value) if value == usize::MAX - 1 => {
                            self.credits_shown = true;
                            self.credits_scroll = ScrollPane::default();
                        }
                        Some(index) => {
                            let entry = self.entries().nth(index).unwrap();
                            let mut actions = Vec::new();
                            if entry.name == "wiki" {
                                actions.push(UiAction::Trigger(crate::game::event_type::Trigger::OpenWiki));
                            }
                            actions.push(UiAction::OpenUri(entry.link.to_owned()));
                            return actions;
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }

    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let style = styles.get("defaultDialog");
        style.drawable("stageBackground").unwrap().draw(
            list,
            Bounds::new(0.0, 0.0, self.width, self.height),
            self.scale,
            1.0,
        );
        list.color = rgba(0xffd37fff);
        let title = bundle.resolve(if self.credits_shown {
            "@credits"
        } else {
            "@about.button"
        });
        list.text(
            title,
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let pane = self.pane();
        list.rect(
            4.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 8.0 * self.scale,
            3.0 * self.scale,
        );
        if self.credits_shown {
            self.draw_credits(list, bundle, styles);
        } else {
            let content = self.content_height();
            let rows = self.content_bounds(pane, content);
            list.push_clip(rows.rect());
            let height = self.row_height();
            for (index, link) in self.entries().enumerate() {
                let (row, button) = self.link_bounds(index, rows, content);
                let y = row.y;
                let top = y + height;
                styles.drawables["grayPanel"].draw(list, row, self.scale, 1.0);
                list.color = link.color;
                list.rect(
                    row.x,
                    y + 5.0 * self.scale,
                    40.0 * self.scale,
                    height - 5.0 * self.scale,
                );
                list.color.r *= 0.6;
                list.color.g *= 0.6;
                list.color.b *= 0.8;
                list.rect(row.x, y, 40.0 * self.scale, 5.0 * self.scale);
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(link.icon).unwrap(),
                    [
                        row.x + 40.0 * self.scale + (height - 5.0 * self.scale) / 2.0,
                        y + height / 2.0,
                    ],
                );
                let text_x = row.x + height + 43.0 * self.scale;
                let text_width = button.x - text_x;
                list.push_clip([text_x, y, text_width, height]);
                list.color = rgba(0xffd37fff);
                list.text(
                    &link.title,
                    [text_x, top - 12.0 * self.scale],
                    self.scale,
                    0.0,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
                list.color = rgba(0xbfbfbfff);
                list.text_wrapped(
                    link.description.clone(),
                    [text_x, top - 37.0 * self.scale],
                    text_width,
                    self.scale,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
                list.pop_clip();
                let hovered = button.contains(self.pointer[0], self.pointer[1]);
                let state = if self.pressed == Some(index) {
                    "down"
                } else if hovered {
                    "over"
                } else {
                    "up"
                };
                styles
                    .get("clearNonei")
                    .drawable(state)
                    .unwrap()
                    .draw(list, button, self.scale, 1.0);
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code("link").unwrap(),
                    [button.x + button.width / 2.0, y + height / 2.0],
                );
            }
            list.pop_clip();
            self.scroll.draw(list, styles, pane, content, self.scale);
        }
        self.draw_button(
            list,
            bundle,
            styles,
            self.back_bounds(),
            "@back",
            Some("left"),
            usize::MAX,
        );
        if !self.credits_shown {
            self.draw_button(
                list,
                bundle,
                styles,
                self.credits_bounds(),
                "@credits",
                None,
                usize::MAX - 1,
            );
        }
        list.reset();
    }

    fn draw_button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        bounds: Bounds,
        text: &str,
        icon: Option<&str>,
        id: usize,
    ) {
        let state = if self.pressed == Some(id) {
            "down"
        } else if bounds.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        list.color = WHITE;
        if let Some(icon) = icon {
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + 30.0 * self.scale, bounds.y + bounds.height / 2.0],
            );
        }
        list.text(
            bundle.resolve(text),
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            ],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    fn draw_credits(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let pane = self.pane();
        let content = self.content_height();
        let rows = self.content_bounds(pane, content);
        list.color = WHITE;
        list.text_wrapped(
            bundle.resolve("@credits.text"),
            [self.width / 2.0, self.height - 72.0 * self.scale],
            pane.width,
            self.scale,
            align::CENTER | align::TOP,
            FontKind::Default,
        );
        if !self.contributors.is_empty() {
            let top = pane.y + pane.height + 43.0 * self.scale;
            list.color = rgba(0xffd37fff);
            list.rect(rows.x, top, rows.width, 3.0 * self.scale);
            list.color = WHITE;
            list.text(
                bundle.resolve("@contributors"),
                [self.width / 2.0, top - 23.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.push_clip(rows.rect());
            list.color = rgba(0xbfbfbfff);
            let offset = self.credits_scroll.offset(pane, content);
            for (index, contributor) in self.contributors.iter().enumerate() {
                let x = rows.x + (index % 3) as f32 * rows.width / 3.0 + 6.0 * self.scale;
                let y = top - 58.0 * self.scale - (index / 3) as f32 * 30.0 * self.scale + offset;
                list.text(
                    contributor,
                    [x, y],
                    self.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
            list.pop_clip();
            self.credits_scroll
                .draw(list, styles, pane, content, self.scale);
        }
    }
}
