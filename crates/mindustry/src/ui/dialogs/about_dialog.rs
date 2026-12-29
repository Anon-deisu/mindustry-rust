// Source: core/src/mindustry/ui/dialogs/AboutDialog.java
// Source: core/src/mindustry/ui/dialogs/BaseDialog.java
// Source: Arc/arc-core/src/arc/scene/ui/Dialog.java
use crate::arc::scene::{event::ButtonPress, ui::scroll_pane::ScrollPane};
use crate::graphics::draw::{DrawList, FontKind, align};
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    fonts::icon_code,
    fragments::menu_fragment::draw_button_label,
    links::{LinkEntry, links},
    menu_builder::MenuAssetSource,
};

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Back,
    Credits,
    Open(usize),
}

pub struct AboutDialog {
    pub shown: bool,
    pub credits_shown: bool,
    pub contributors: Vec<String>,
    pub ios: bool,
    pub steam: bool,
    links: Vec<LinkEntry>,
    stage: Bounds,
    frame: Bounds,
    title: Bounds,
    footer: [f32; 2],
    links_table: Bounds,
    credits_text: Bounds,
    credits_table: Bounds,
    columns: Option<[f32; 3]>,
    scale: f32,
    scroll: ScrollPane,
    credits_scroll: ScrollPane,
    pub(super) pointer: [f32; 2],
    pressed: ButtonPress<Button>,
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
            stage: Bounds::default(),
            frame: Bounds::default(),
            title: Bounds::default(),
            footer: [0.0; 2],
            links_table: Bounds::default(),
            credits_text: Bounds::default(),
            credits_table: Bounds::default(),
            columns: None,
            scale: 1.0,
            scroll: ScrollPane::default(),
            credits_scroll: ScrollPane::default(),
            pointer: [0.0, 0.0],
            pressed: ButtonPress::default(),
        }
    }
    pub fn set_contributors(&mut self, text: &str) {
        self.contributors = text.lines().map(str::to_owned).collect();
        self.columns = None;
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.credits_shown = false;
        self.scroll = ScrollPane::default();
        self.pressed.reset();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.stage = Bounds::new(0.0, 0.0, width, height);
        self.scale = scale;
        self.columns = None;
        self.scroll = ScrollPane::default();
        self.credits_scroll = ScrollPane::default();
        self.pressed.reset();
    }
    fn entries(&self) -> impl Iterator<Item = &LinkEntry> {
        self.links.iter().filter(|link| {
            !(self.ios || self.steam)
                || !["google-play", "itch.io", "dev-builds", "f-droid"].contains(&link.name)
        })
    }
    pub fn update(&mut self, delta: f32) {
        self.scroll.act(delta);
        if self.credits_shown {
            self.credits_scroll.act(delta);
        }
    }
    pub fn prepare(
        &mut self,
        frame: Bounds,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
    ) {
        self.frame = frame;
        let s = self.scale;
        let line = metrics.line_height(FontKind::Default, s);
        let [left, right, top, bottom] = atlas.drawable_padding("window-empty").map(|p| p * s);
        self.title = Bounds::new(
            frame.x + left,
            frame.y + frame.height - top - line,
            frame.width - left - right,
            line,
        );
        let cx = self.title.x + self.title.width / 2.0;
        self.footer = [cx, frame.y + bottom + 6.0 * s];
        // The BaseDialog underline takes 3 + 2*4; Dialog wraps both the
        // content and button tables and their cells with pad 3.
        let y = self.footer[1] + 76.0 * s;
        let body = Bounds::new(
            self.title.x + 6.0 * s,
            y,
            self.title.width - 12.0 * s,
            self.title.y - 17.0 * s - y,
        );
        let [w, h] = self.row_size();
        let total = (h + 5.0 * s) * self.entries().count() as f32;
        let pane_style = styles.get("defaultPane");
        self.scroll.set_style(pane_style, atlas, s);
        let pane_height = body.height.min(self.scroll.preferred_size([w, total])[1]);
        let pane = Bounds::new(
            body.x,
            body.y + (body.height - pane_height) / 2.0,
            body.width,
            pane_height,
        );
        let table = self.scroll.layout(pane, [w, total]);
        self.links_table = Bounds::new(
            table.x + (table.width - w) / 2.0,
            table.y + (table.height - total) / 2.0,
            w,
            total,
        );
        if !self.credits_shown {
            return;
        }
        let columns = self.columns.get_or_insert_with(|| {
            let mut widths = [0.0_f32; 3];
            for (i, name) in self.contributors.iter().enumerate() {
                widths[i % 3] =
                    widths[i % 3].max(metrics.width(name, FontKind::Default, s) + 12.0 * s);
            }
            widths
        });
        self.credits_scroll.set_style(pane_style, atlas, s);
        let size = [
            columns.iter().sum(),
            self.contributors.len().div_ceil(3) as f32 * (line + 6.0 * s),
        ];
        let [pref_width, pref_height] = self.credits_scroll.preferred_size(size);
        let text = bundle.resolve("@credits.text");
        let width = body.width.min(if self.contributors.is_empty() {
            metrics.width(text, FontKind::Default, s)
        } else {
            pref_width.max(metrics.width(bundle.resolve("@contributors"), FontKind::Default, s))
        });
        let text_height = metrics.wrapped_height(text, FontKind::Default, s, width);
        let extra = if self.contributors.is_empty() {
            0.0
        } else {
            line + 21.0 * s
        };
        let height = (text_height + extra + pref_height).min(body.height);
        let x = cx - width / 2.0;
        let y = body.y + (body.height - height) / 2.0;
        self.credits_text = Bounds::new(x, y + height - text_height, width, text_height);
        if !self.contributors.is_empty() {
            self.credits_table = self
                .credits_scroll
                .layout(Bounds::new(x, y, width, height - text_height - extra), size);
        }
    }
    fn row_size(&self) -> [f32; 2] {
        let [w, h] = if self.stage.height > self.stage.width {
            [400.0, 90.0]
        } else {
            [600.0, 80.0]
        };
        [w * self.scale, h * self.scale]
    }
    fn link_bounds(&self, index: usize) -> (Bounds, Bounds, Bounds) {
        let s = self.scale;
        let [w, h] = self.row_size();
        let rows = self.links_table;
        let y = rows.y + rows.height - (index + 1) as f32 * (h + 5.0 * s);
        // Table centers all four fixed-width cells even when their total
        // exceeds the row's width. Only the outer ScrollPane clips them.
        let icon = h - 5.0 * s;
        let text = w - 100.0 * s - h;
        let x = rows.x + (w - (40.0 * s + icon + 8.0 * s + text + icon)) / 2.0;
        (
            Bounds::new(rows.x, y, w, h),
            Bounds::new(x + 40.0 * s, y, icon, h),
            Bounds::new(x + 48.0 * s + icon + text, y, icon, h),
        )
    }
    fn back_bounds(&self, credits: bool) -> Bounds {
        let x = self.footer[0] - if credits { 105.0 } else { 208.0 } * self.scale;
        Bounds::new(x, self.footer[1], 210.0 * self.scale, 64.0 * self.scale)
    }
    fn credits_bounds(&self) -> Bounds {
        Bounds::new(
            self.footer[0] + 8.0 * self.scale,
            self.footer[1],
            200.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<Button> {
        let [x, y] = self.pointer;
        if self.back_bounds(self.credits_shown).contains(x, y) {
            return Some(Button::Back);
        }
        if !self.credits_shown && self.credits_bounds().contains(x, y) {
            return Some(Button::Credits);
        }
        if !self.credits_shown && self.scroll.area.contains(x, y) {
            for (index, _) in self.entries().enumerate() {
                let (_, _, button) = self.link_bounds(index);
                if button.contains(x, y) {
                    return Some(Button::Open(index));
                }
            }
        }
        None
    }
    fn back(&mut self) {
        self.pressed.reset();
        self.credits_scroll.cancel();
        self.scroll.cancel();
        if self.credits_shown {
            self.credits_shown = false;
        } else {
            self.shown = false;
        }
    }
    pub fn scroll_horizontal(&mut self, amount: f32) {
        if self.credits_shown {
            self.credits_scroll.wheel(amount, 0.0);
        } else {
            self.scroll.wheel(amount, 0.0);
        }
    }
    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
        let scroll = if self.credits_shown {
            &mut self.credits_scroll
        } else {
            &mut self.scroll
        };
        match event {
            UiInput::PointerMoved { x, y } => {
                if scroll.drag([x, y]) {
                    self.pressed.cancel();
                }
                self.pointer = [x, y];
            }
            UiInput::KeyEscape => self.back(),
            UiInput::Scroll { amount } => scroll.wheel(0.0, amount),
            UiInput::PointerDown => {
                let target = if scroll.press(self.pointer, true) {
                    None
                } else {
                    self.hit()
                };
                self.pressed.touch_down(target);
            }
            UiInput::PointerUp => {
                if scroll.release(self.pointer) {
                    self.pressed.cancel();
                }
                let pressed = self.pressed.release();
                if pressed == self.hit() {
                    match pressed {
                        Some(Button::Back) => self.back(),
                        Some(Button::Credits) => {
                            self.credits_shown = true;
                            self.credits_scroll = ScrollPane::default();
                        }
                        Some(Button::Open(index)) => {
                            let entry = self.entries().nth(index).unwrap();
                            let mut actions = Vec::new();
                            if entry.name == "wiki" {
                                actions.push(UiAction::Trigger(
                                    crate::game::event_type::Trigger::OpenWiki,
                                ));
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

    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
    ) {
        self.draw_dialog(list, bundle, styles, metrics, atlas, false);
        if self.credits_shown {
            self.draw_dialog(list, bundle, styles, metrics, atlas, true);
        }
        list.reset();
    }

    fn draw_dialog(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
        credits: bool,
    ) {
        let s = self.scale;
        let style = styles.get("defaultDialog");
        style
            .drawable("stageBackground")
            .unwrap()
            .draw(list, self.stage, s, 1.0);
        style
            .drawable("background")
            .unwrap()
            .draw(list, self.frame, s, 1.0);
        let title = self.title;
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve(if credits { "@credits" } else { "@about.button" }),
            [title.x + title.width / 2.0, title.y + title.height / 2.0],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            title.x + 4.0 * s,
            title.y - 7.0 * s,
            title.width - 8.0 * s,
            3.0 * s,
        );
        if credits {
            self.draw_credits(list, bundle, styles);
        } else {
            self.draw_links(list, styles, metrics);
        }
        let mut button = |id, bounds: Bounds, text: &str, icon| {
            let state = self.button_state(id, bounds, self.credits_shown == credits);
            styles
                .get("defaultt")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            list.color = WHITE;
            draw_button_label(
                list,
                bounds,
                icon,
                bundle.resolve(text),
                false,
                true,
                s,
                metrics,
                atlas,
            );
        };
        button(
            Button::Back,
            self.back_bounds(credits),
            "@back",
            icon_code("left"),
        );
        if !credits {
            button(Button::Credits, self.credits_bounds(), "@credits", None);
        }
    }

    fn button_state(&self, id: Button, bounds: Bounds, active: bool) -> &'static str {
        let over = active && bounds.contains(self.pointer[0], self.pointer[1]);
        if self.pressed.is_visual_pressed(id, over) {
            "down"
        } else if over {
            "over"
        } else {
            "up"
        }
    }

    fn draw_links(&self, list: &mut DrawList, styles: &Styles, metrics: &impl TextMetrics) {
        let s = self.scale;
        let area = self.scroll.area;
        list.push_clip(area.rect());
        for (index, link) in self.entries().enumerate() {
            let (row, icon, button) = self.link_bounds(index);
            if row.y + row.height <= area.y || row.y >= area.y + area.height {
                continue;
            }
            let cy = row.y + row.height / 2.0;
            let strip = icon.x - 40.0 * s;
            styles.drawables["grayPanel"].draw(list, row, s, 1.0);
            list.color = link.color;
            list.rect(strip, row.y + 5.0 * s, 40.0 * s, row.height - 5.0 * s);
            list.color.r *= 0.6;
            list.color.g *= 0.6;
            list.color.b *= 0.8;
            list.rect(strip, row.y, 40.0 * s, 5.0 * s);
            styles.drawables["grayPanel"].draw(list, icon, s, 1.0);
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code(link.icon).unwrap(),
                [icon.x + icon.width / 2.0, cy],
            );
            let x = icon.x + icon.width + 8.0 * s;
            let width = button.x - x;
            let description =
                metrics.wrapped_height(&link.description, FontKind::Default, s, width);
            list.color = rgba(0xffd37fff);
            list.text(
                &link.title,
                [x, cy + description / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.color = rgba(0xbfbfbfff);
            list.text_wrapped(
                link.description.clone(),
                [x, cy - self.title.height / 2.0],
                width,
                s,
                align::LEFT,
                FontKind::Default,
            );
            let state = self.button_state(
                Button::Open(index),
                button,
                !self.credits_shown && area.contains(self.pointer[0], self.pointer[1]),
            );
            styles
                .get("clearNonei")
                .drawable(state)
                .unwrap()
                .draw(list, button, s, 1.0);
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code("link").unwrap(),
                [button.x + button.width / 2.0, cy],
            );
        }
        list.pop_clip();
        self.scroll
            .draw_bars(list, styles.get("defaultPane"), s, WHITE);
    }

    fn draw_credits(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let s = self.scale;
        let text = self.credits_text;
        let cx = text.x + text.width / 2.0;
        list.color = WHITE;
        list.text_wrapped(
            bundle.resolve("@credits.text"),
            [cx, text.y + text.height / 2.0],
            text.width,
            s,
            align::CENTER,
            FontKind::Default,
        );
        if self.contributors.is_empty() {
            return;
        }
        let line = self.title.height;
        list.color = rgba(0xffd37fff);
        list.rect(text.x, text.y - 9.0 * s, text.width, 3.0 * s);
        list.color = WHITE;
        list.text(
            bundle.resolve("@contributors"),
            [cx, text.y - 15.0 * s - line / 2.0],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let area = self.credits_scroll.area;
        let columns = self.columns.unwrap();
        let table = self.credits_table;
        let h = line + 6.0 * s;
        let top = table.y + (table.height + self.contributors.len().div_ceil(3) as f32 * h) / 2.0;
        list.push_clip(area.rect());
        list.color = rgba(0xbfbfbfff);
        for (row, names) in self.contributors.chunks(3).enumerate() {
            let y = top - (row as f32 + 0.5) * h;
            if y + h / 2.0 <= area.y || y - h / 2.0 >= area.y + area.height {
                continue;
            }
            let mut x = table.x + 6.0 * s;
            for (name, width) in names.iter().zip(columns) {
                list.text(name, [x, y], s, 0.0, align::LEFT, FontKind::Default);
                x += width;
            }
        }
        list.pop_clip();
        self.credits_scroll
            .draw_bars(list, styles.get("defaultPane"), s, WHITE);
    }
}
