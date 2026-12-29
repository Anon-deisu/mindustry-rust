// Source: core/src/mindustry/core/UI.java (showErrorMessage, showException, showInfo, showInfoFade, showText, showSmall)
use super::{
    Bundle, Styles, UiInput,
    dialogs::load_dialog::MissingAssets,
    element::{Bounds, TextMetrics, WHITE, alpha},
    fragments::menu_fragment::MenuPlatform,
    menu_builder::MenuAssetSource,
};
use crate::{
    arc::graphics::Color,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
};

pub struct InfoFade {
    pub text: String,
    pub duration: f32,
    pub elapsed: f32,
    margin_top: f32,
}
impl InfoFade {
    pub(super) fn new(text: impl Into<String>, duration: f32, margin_top: f32) -> Self {
        Self {
            text: text.into(),
            duration,
            elapsed: 0.0,
            margin_top,
        }
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, scene: Bounds, scale: f32) {
        let p = (self.elapsed / self.duration).clamp(0.0, 1.0);
        list.color = alpha(WHITE, 1.0 - crate::arc::math::Interp::FADE.apply(p));
        list.text(
            bundle.resolve(&self.text),
            [
                scene.x + scene.width / 2.0,
                scene.y + scene.height - self.margin_top - 10.0 * scale,
            ],
            scale,
            0.0,
            align::CENTER | align::TOP,
            FontKind::Outline,
        );
        list.reset();
    }
}

// Source: core/src/mindustry/ui/fragments/FadeInFragment.java
#[derive(Default)]
pub(super) struct FadeInFragment {
    time: f32,
}
impl FadeInFragment {
    pub fn act(&mut self) {
        // Arc advances once per scene act, independently of simulation ticks or frame delta.
        if self.time <= 1.0 {
            self.time += 1.0 / 40.0;
        }
    }
    pub fn draw(&self, list: &mut DrawList, [width, height]: [f32; 2]) {
        if self.time <= 1.0 {
            list.color = alpha(Color::BLACK, 1.0 - self.time);
            list.rect(0.0, 0.0, width, height);
            list.reset();
        }
    }
}

pub(super) enum MessageKind {
    Info,
    MissingAssets(MissingAssets),
    SerpuloRework,
    Small(String),
    Text { title: String, align: i32 },
    Error,
    Exception(Details),
}

#[derive(Default)]
pub(super) struct Details {
    text: String,
    expanded: bool,
    button: Bounds,
    pane: Bounds,
    offset: f32,
    max_offset: f32,
}

struct Message {
    kind: MessageKind,
    text: String,
    ok: Bounds,
    alpha: f32,
    hiding: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Ok,
    Details,
}

#[derive(Default)]
pub struct MessageDialogs {
    dialogs: Vec<Message>,
    pointer: [f32; 2],
    pressed: Option<Button>,
}

impl MessageDialogs {
    pub fn shown(&self) -> bool {
        !self.dialogs.is_empty()
    }
    pub(super) fn show(&mut self, text: String, kind: MessageKind) {
        self.pressed = None;
        self.dialogs.push(Message {
            kind,
            text,
            ok: Bounds::default(),
            alpha: 0.0,
            hiding: false,
        });
    }
    pub fn show_serpulo_rework(&mut self) {
        self.show("@campaign.rework.serpulo".into(), MessageKind::SerpuloRework);
    }
    pub fn show_missing_assets(&mut self, rows: Vec<String>) {
        self.show(
            "@save.assets.missing.info".into(),
            MessageKind::MissingAssets(MissingAssets::new(rows)),
        );
    }
    pub(super) fn show_exception(&mut self, text: &str, error: &dyn std::error::Error) {
        use std::fmt::Write;
        let mut cause = error;
        let mut details = Details::default();
        loop {
            writeln!(details.text, "> {cause:?}").unwrap();
            let Some(source) = cause.source() else { break };
            cause = source;
        }
        self.show(
            format!("{text}\n[lightgray]({cause})"),
            MessageKind::Exception(details),
        );
    }
    pub(super) fn update(&mut self, delta_seconds: f32) {
        // UI.loadSync sets the default Arc dialog show/hide actions to 0.1 seconds.
        self.dialogs.retain_mut(|dialog| {
            if let MessageKind::MissingAssets(assets) = &mut dialog.kind {
                assets.update(delta_seconds);
            }
            if dialog.hiding {
                dialog.alpha -= delta_seconds / 0.1;
                dialog.alpha > 0.0
            } else {
                dialog.alpha = (dialog.alpha + delta_seconds / 0.1).min(1.0);
                true
            }
        });
    }
    pub(super) fn input(&mut self, input: UiInput) {
        let dialog = self.dialogs.last_mut().unwrap();
        if dialog.hiding {
            return;
        }
        let [x, y] = self.pointer;
        if let MessageKind::MissingAssets(assets) = &mut dialog.kind {
            assets.input(&input, self.pointer);
        }
        match input {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape
                if !matches!(dialog.kind, MessageKind::SerpuloRework | MessageKind::MissingAssets(_)) =>
            {
                dialog.hiding = true
            }
            UiInput::KeyEnter if matches!(dialog.kind, MessageKind::Info) => dialog.hiding = true,
            UiInput::PointerDown => self.pressed = dialog.hit(x, y),
            UiInput::PointerUp => {
                let hit = dialog.hit(x, y);
                if self.pressed.take() == hit {
                    match hit {
                        Some(Button::Ok) => dialog.hiding = true,
                        Some(Button::Details) => {
                            match &mut dialog.kind {
                                MessageKind::Exception(details) => details.expanded = !details.expanded,
                                MessageKind::MissingAssets(assets) => assets.expanded = !assets.expanded,
                                _ => unreachable!(),
                            }
                        }
                        None => {}
                    }
                }
            }
            UiInput::Scroll { amount } => {
                if let MessageKind::Exception(details) = &mut dialog.kind {
                    if details.expanded && details.pane.contains(x, y) {
                        details.offset =
                            (details.offset + amount * 40.0).clamp(0.0, details.max_offset);
                    }
                }
            }
            _ => {}
        }
    }
    pub(super) fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        metrics: &impl TextMetrics,
        [width, height]: [f32; 2],
        scale: f32,
        platform: MenuPlatform,
    ) {
        let screen = Bounds::new(0.0, 0.0, width, height);
        let scene = Bounds::new(
            platform.margin_left,
            platform.margin_bottom,
            width - platform.margin_left - platform.margin_right,
            height - platform.margin_top - platform.margin_bottom,
        );
        let style = styles.get("defaultDialog");
        let count = self.dialogs.len();
        for (index, dialog) in self.dialogs.iter_mut().enumerate() {
            let start = list.commands.len();
            style
                .drawable("stageBackground")
                .unwrap()
                .draw(list, screen, scale, 1.0);
            let text = bundle.resolve(&dialog.text);
            let [left, right, top, bottom] =
                atlas.drawable_padding("window-empty").map(|v| v * scale);
            let content = Bounds::new(
                scene.x + left,
                scene.y + bottom,
                scene.width - left - right,
                scene.height - top - bottom,
            );
            match &mut dialog.kind {
                MessageKind::MissingAssets(assets) => {
                    style
                        .drawable("background")
                        .unwrap()
                        .draw(list, scene, scale, 1.0);
                    dialog.ok = assets.draw(list, bundle, styles, metrics, content, scale, text);
                }
                MessageKind::Error | MessageKind::Exception(_) => {
                    style
                        .drawable("background")
                        .unwrap()
                        .draw(list, scene, scale, 1.0);
                    dialog.ok = draw_error(
                        list,
                        bundle,
                        metrics,
                        content,
                        scale,
                        text,
                        &mut dialog.kind,
                    );
                }
                MessageKind::SerpuloRework => {
                    style
                        .drawable("background")
                        .unwrap()
                        .draw(list, scene, scale, 1.0);
                    let cx = content.x + content.width / 2.0;
                    let title_top = content.y + content.height;
                    let title_height = metrics.line_height(FontKind::Default, scale);
                    list.color = Pal::ACCENT;
                    list.text(
                        bundle.resolve("@campaign.rework.title"),
                        [cx, title_top - title_height / 2.0],
                        scale,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                    list.rect(
                        content.x + 4.0 * scale,
                        title_top - title_height - 7.0 * scale,
                        content.width - 8.0 * scale,
                        3.0 * scale,
                    );
                    dialog.ok = Bounds::new(
                        cx - 140.0 * scale,
                        content.y + 6.0 * scale,
                        280.0 * scale,
                        64.0 * scale,
                    );
                    list.color = WHITE;
                    let center = (title_top - title_height - 11.0 * scale
                        + dialog.ok.y + dialog.ok.height) / 2.0;
                    list.text_wrapped(
                        text,
                        [cx, center],
                        (500.0 * scale).min(content.width - 12.0 * scale),
                        scale,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
                kind => {
                    dialog.ok = draw_message(
                        list,
                        styles,
                        bundle,
                        metrics,
                        content,
                        scale,
                        text,
                        kind,
                        [left, right, top, bottom],
                    );
                }
            }
            let hovered = (index + 1 == count)
                .then(|| dialog.hit(self.pointer[0], self.pointer[1]))
                .flatten();
            let mut draw_button =
                |id: Button, bounds: Bounds, label: &str, style: &str, checked: bool| {
                    let state = if hovered == Some(id) && self.pressed == Some(id) {
                        "down"
                    } else if checked {
                        "checked"
                    } else if hovered == Some(id) {
                        "over"
                    } else {
                        "up"
                    };
                    styles
                        .get(style)
                        .drawable(state)
                        .unwrap()
                        .draw(list, bounds, scale, 1.0);
                    list.color = WHITE;
                    let text = bundle.resolve(label);
                    let mut center = [
                        bounds.x + bounds.width / 2.0,
                        bounds.y + bounds.height / 2.0,
                    ];
                    if matches!(dialog.kind, MessageKind::SerpuloRework) {
                        let width = metrics.width(text, FontKind::Default, scale);
                        super::icon_draw::centered(
                            list,
                            super::fonts::icon_code("ok").unwrap(),
                            [center[0] - width / 2.0 - 2.0 * scale, center[1]],
                        );
                        center[0] += 18.0 * scale;
                    }
                    list.text(
                        text,
                        center,
                        scale,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                };
            if let MessageKind::Exception(details) = &dialog.kind {
                draw_button(
                    Button::Details,
                    details.button,
                    "@details",
                    "togglet",
                    details.expanded,
                );
            }
            if let MessageKind::MissingAssets(assets) = &dialog.kind {
                draw_button(
                    Button::Details,
                    assets.button,
                    "@save.assets.missing.list",
                    "togglet",
                    assets.expanded,
                );
            }
            draw_button(Button::Ok, dialog.ok, "@ok", "defaultt", false);
            for command in &mut list.commands[start..] {
                command.color.a *= dialog.alpha;
            }
            list.reset();
        }
    }
}

impl Message {
    fn hit(&self, x: f32, y: f32) -> Option<Button> {
        if self.ok.contains(x, y) {
            return Some(Button::Ok);
        }
        if let MessageKind::Exception(details) = &self.kind {
            if details.button.contains(x, y) {
                return Some(Button::Details);
            }
        }
        if let MessageKind::MissingAssets(assets) = &self.kind {
            if assets.button.contains(x, y) {
                return Some(Button::Details);
            }
        }
        None
    }
}

// Dialog adds 3 units of padding to cont, buttons and their default cells.
// showSmall uses an unwrapped label and title separator, unlike showText's fixed-width body.
fn draw_message(
    list: &mut DrawList,
    styles: &Styles,
    bundle: &Bundle,
    metrics: &impl TextMetrics,
    content: Bounds,
    s: f32,
    text: &str,
    kind: &MessageKind,
    [left, right, top, bottom]: [f32; 4],
) -> Bounds {
    let font = FontKind::Default;
    let (title, width, margin, separator, alignment) = match kind {
        MessageKind::Info => ("", 400.0 * s, 15.0, 0.0, align::CENTER),
        MessageKind::Small(title) => (
            bundle.resolve(title),
            metrics.width(text, font, s),
            10.0,
            7.0,
            align::LEFT,
        ),
        MessageKind::Text { title, align } => (bundle.resolve(title), 400.0 * s, 0.0, 8.0, *align),
        _ => unreachable!(),
    };
    let pad = (margin + 6.0) * s;
    let small = matches!(kind, MessageKind::Small(_));
    let body_height =
        metrics.wrapped_height(text, font, s, if small { f32::INFINITY } else { width });
    let title_height = metrics.wrapped_height(title, font, s, f32::INFINITY);
    let inner_width = (width + pad * 2.0)
        .max(124.0 * s)
        .max(metrics.width(title, font, s));
    let inner_height = title_height + (separator + 64.0) * s + pad * 2.0 + body_height;
    let x = (content.x + (content.width - inner_width) / 2.0).round();
    let y = (content.y + (content.height - inner_height) / 2.0).round();
    let cx = x + inner_width / 2.0;
    styles
        .get("defaultDialog")
        .drawable("background")
        .unwrap()
        .draw(
            list,
            Bounds::new(
                x - left,
                y - bottom,
                inner_width + left + right,
                inner_height + top + bottom,
            ),
            s,
            1.0,
        );
    let title_bottom = y + inner_height - title_height;
    list.color = Pal::ACCENT;
    list.text(
        title,
        [x, title_bottom + title_height / 2.0],
        s,
        0.0,
        align::LEFT,
        font,
    );
    if small {
        list.rect(
            x + 2.0 * s,
            title_bottom - 5.0 * s,
            inner_width - 4.0 * s,
            3.0 * s,
        );
    } else if matches!(kind, MessageKind::Text { .. }) {
        list.rect(cx - width / 2.0, title_bottom - 9.0 * s, width, 4.0 * s);
    }
    list.color = WHITE;
    let body_y = y + 64.0 * s + pad;
    let body_x = if alignment & align::LEFT != 0 {
        cx - width / 2.0
    } else if alignment & align::RIGHT != 0 {
        cx + width / 2.0
    } else {
        cx
    };
    let anchor_y = if alignment & align::TOP != 0 {
        body_y + body_height
    } else if alignment & align::BOTTOM != 0 {
        body_y
    } else {
        body_y + body_height / 2.0
    };
    if small {
        list.text(text, [body_x, anchor_y], s, 0.0, alignment, font);
    } else {
        list.text_wrapped(text, [body_x, anchor_y], width, s, alignment, font);
    }
    Bounds::new(cx - 55.0 * s, y + 7.0 * s, 110.0 * s, 50.0 * s)
}

fn draw_error(
    list: &mut DrawList,
    bundle: &Bundle,
    metrics: &impl TextMetrics,
    content: Bounds,
    s: f32,
    text: &str,
    kind: &mut MessageKind,
) -> Bounds {
    let cx = content.x + content.width / 2.0;
    let font = FontKind::Default;
    let line = metrics.line_height(font, s);
    let exception = matches!(kind, MessageKind::Exception(_));
    let text_pad = if exception { 3.0 } else { 2.0 } * s;
    let width = content.width - 36.0 * s - 2.0 * text_pad;
    let text_height = metrics.wrapped_height(text, font, s, width);
    let button_pad = if exception { 3.0 } else { 4.0 } * s;
    let base_height = line + 14.0 * s + text_height + 2.0 * text_pad + 2.0 * button_pad + 50.0 * s;
    let mut height = base_height;
    if let MessageKind::Exception(details) = kind {
        height += 4.0 * s;
        if details.expanded {
            let pane_width = content.width - 40.0 * s;
            let full =
                metrics.wrapped_height(&details.text, font, s, pane_width - 28.0 * s) + 28.0 * s;
            let visible = full.min((content.height - line - 42.0 * s - height).max(0.0));
            details.max_offset = full - visible;
            details.offset = details.offset.min(details.max_offset);
            details.pane.width = pane_width;
            details.pane.height = visible;
            height += visible;
        }
    }
    let top = content.y + (content.height - line - 6.0 * s + height) / 2.0;
    list.color = WHITE;
    list.text(
        bundle.resolve("@error.title"),
        [cx, top - 3.0 * s - line / 2.0],
        s,
        0.0,
        align::CENTER,
        font,
    );
    list.color = Color::SCARLET;
    list.rect(cx - 150.0 * s, top - line - 12.0 * s, 300.0 * s, 4.0 * s);
    list.color = WHITE;
    list.text_wrapped(
        text,
        [cx, top - line - 14.0 * s - text_pad - text_height / 2.0],
        width,
        s,
        align::CENTER,
        font,
    );
    let button_y = top - base_height + button_pad;
    if let MessageKind::Exception(details) = kind {
        details.button = Bounds::new(cx - 183.0 * s, button_y, 180.0 * s, 50.0 * s);
        if details.expanded {
            let pane = &mut details.pane;
            pane.x = cx - pane.width / 2.0;
            pane.y = top - height + 2.0 * s;
            list.push_clip(pane.rect());
            list.color = Color::LIGHT_GRAY;
            list.text_wrapped(
                &details.text,
                [
                    pane.x + 14.0 * s,
                    pane.y + pane.height - 14.0 * s + details.offset,
                ],
                pane.width - 28.0 * s,
                s,
                align::LEFT | align::TOP,
                font,
            );
            list.pop_clip();
        }
        Bounds::new(cx + 3.0 * s, button_y, 110.0 * s, 50.0 * s)
    } else {
        Bounds::new(cx - 60.0 * s, button_y, 120.0 * s, 50.0 * s)
    }
}
