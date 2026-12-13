// Source: core/src/mindustry/ui/dialogs/AboutDialog.java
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
    scroll: f32,
    credits_scroll: f32,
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
            scroll: 0.0,
            credits_scroll: 0.0,
            pointer: [0.0, 0.0],
            pressed: None,
        }
    }
    pub fn set_contributors(&mut self, text: &str) {
        self.contributors = text
            .trim_end_matches('\n')
            .split('\n')
            .map(str::to_owned)
            .collect();
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.credits_shown = false;
        self.scroll = 0.0;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    fn entries(&self) -> impl Iterator<Item = &LinkEntry> {
        self.links.iter().filter(|link| {
            !(self.ios || self.steam)
                || !["google-play", "itch.io", "dev-builds", "f-droid"].contains(&link.name)
        })
    }
    fn pane(&self) -> Bounds {
        let width = (if self.height > self.width {
            400.0
        } else {
            600.0
        }) * self.scale;
        Bounds::new(
            (self.width - width) / 2.0,
            82.0 * self.scale,
            width,
            self.height - 154.0 * self.scale,
        )
    }
    fn row_height(&self) -> f32 {
        (if self.height > self.width { 90.0 } else { 80.0 }) * self.scale
    }
    fn back_bounds(&self) -> Bounds {
        let x = if self.credits_shown {
            (self.width - 210.0 * self.scale) / 2.0
        } else {
            self.width / 2.0 - 205.0 * self.scale
        };
        Bounds::new(x, 8.0 * self.scale, 210.0 * self.scale, 64.0 * self.scale)
    }
    fn credits_bounds(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 + 5.0 * self.scale,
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
        let height = self.row_height();
        if pane.contains(x, y) {
            for (index, _) in self.entries().enumerate() {
                let top =
                    pane.y + pane.height + self.scroll - index as f32 * (height + 5.0 * self.scale);
                let button = Bounds::new(
                    pane.x + pane.width - height + 5.0 * self.scale,
                    top - height,
                    height - 5.0 * self.scale,
                    height,
                );
                if button.contains(x, y) {
                    return Some(index);
                }
            }
        }
        None
    }
    fn back(&mut self) {
        if self.credits_shown {
            self.credits_shown = false;
        } else {
            self.shown = false;
        }
    }
    pub fn input(&mut self, event: UiInput, clicked: &mut bool) -> Vec<UiAction> {
        match event {
            UiInput::TextField(_) => {}
            UiInput::KeyLeft
            | UiInput::KeyRight
            | UiInput::KeyHome
            | UiInput::KeyEnd
            | UiInput::KeyDelete
            | UiInput::SelectAll
            | UiInput::KeyBindingEvent(_) => {}
            UiInput::Text(_)
            | UiInput::KeyBackspace
            | UiInput::KeyEnter
            | UiInput::KeyUp
            | UiInput::KeyDown
            | UiInput::KeyTab
            | UiInput::KeyF5
            | UiInput::PointerRightDown => {}
            UiInput::KeyShiftEnter
            | UiInput::PointerRightUp
            | UiInput::PointerMiddleDown
            | UiInput::PointerMiddleUp => {}
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => self.back(),
            UiInput::Scroll { amount } => {
                let pane = self.pane();
                if self.credits_shown {
                    let content_height =
                        self.contributors.len().div_ceil(3) as f32 * 30.0 * self.scale;
                    self.credits_scroll = (self.credits_scroll + amount * 40.0 * self.scale).clamp(
                        0.0,
                        (content_height - pane.height + 140.0 * self.scale).max(0.0),
                    );
                } else {
                    let content_height =
                        self.entries().count() as f32 * (self.row_height() + 5.0 * self.scale);
                    self.scroll = (self.scroll + amount * 40.0 * self.scale)
                        .clamp(0.0, (content_height - pane.height).max(0.0));
                }
            }
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    *clicked |= pressed.is_some();
                    match pressed {
                        Some(usize::MAX) => self.back(),
                        Some(value) if value == usize::MAX - 1 => {
                            self.credits_shown = true;
                            self.credits_scroll = 0.0;
                        }
                        Some(index) => {
                            let entry = self.entries().nth(index).unwrap();
                            return vec![if entry.name == "wiki" {
                                UiAction::OpenWiki(entry.link.to_owned())
                            } else {
                                UiAction::OpenUri(entry.link.to_owned())
                            }];
                        }
                        None => {}
                    }
                }
            }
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
            pane.x,
            self.height - 54.0 * self.scale,
            pane.width,
            3.0 * self.scale,
        );
        if self.credits_shown {
            self.draw_credits(list, bundle);
        } else {
            list.push_clip(pane.rect());
            let height = self.row_height();
            for (index, link) in self.entries().enumerate() {
                let top =
                    pane.y + pane.height + self.scroll - index as f32 * (height + 5.0 * self.scale);
                let y = top - height;
                list.color = rgba(0x191919ff);
                list.rect(pane.x, y, pane.width, height);
                list.color = link.color;
                list.rect(
                    pane.x,
                    y + 5.0 * self.scale,
                    40.0 * self.scale,
                    height - 5.0 * self.scale,
                );
                list.color.r *= 0.6;
                list.color.g *= 0.6;
                list.color.b *= 0.8;
                list.rect(pane.x, y, 40.0 * self.scale, 5.0 * self.scale);
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(link.icon).unwrap(),
                    [
                        pane.x + 40.0 * self.scale + (height - 5.0 * self.scale) / 2.0,
                        y + height / 2.0,
                    ],
                );
                let text_x = pane.x + height + 43.0 * self.scale;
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
                    pane.width - 100.0 * self.scale - height,
                    self.scale,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
                let button = Bounds::new(
                    pane.x + pane.width - height + 5.0 * self.scale,
                    y,
                    height - 5.0 * self.scale,
                    height,
                );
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
    fn draw_credits(&self, list: &mut DrawList, bundle: &Bundle) {
        let pane = self.pane();
        list.color = WHITE;
        list.text_wrapped(
            bundle.resolve("@credits.text"),
            [self.width / 2.0, pane.y + pane.height],
            pane.width,
            self.scale,
            align::CENTER | align::TOP,
            FontKind::Default,
        );
        if !self.contributors.is_empty() {
            let top = pane.y + pane.height - 95.0 * self.scale;
            list.color = rgba(0xffd37fff);
            list.rect(pane.x, top, pane.width, 3.0 * self.scale);
            list.color = WHITE;
            list.text(
                bundle.resolve("@contributors"),
                [self.width / 2.0, top - 23.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.push_clip([pane.x, pane.y, pane.width, top - pane.y - 43.0 * self.scale]);
            list.color = rgba(0xbfbfbfff);
            for (index, contributor) in self.contributors.iter().enumerate() {
                let x = pane.x + (index % 3) as f32 * pane.width / 3.0 + 6.0 * self.scale;
                let y = top - 58.0 * self.scale - (index / 3) as f32 * 30.0 * self.scale
                    + self.credits_scroll;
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
        }
    }
}
