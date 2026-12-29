// Source: core/src/mindustry/core/UI.java (showErrorMessage, showException, showInfo, showStartupInfo, showInfoText, showInfoFade, showText, showSmall)
use super::{
    Bundle, Styles, UiInput,
    dialogs::{base_dialog::DialogFade, load_dialog::MissingAssets},
    element::{Bounds, TextMetrics, WHITE, alpha},
    fragments::menu_fragment::{MenuPlatform, draw_button_label},
    menu_builder::MenuAssetSource,
};
use crate::{
    arc::{graphics::Color, math::Interp, scene::ui::scroll_pane::ScrollPane},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
};
use std::{cell::RefCell, rc::Rc};

// Arc Element.actions uses SequenceAction: each act runs exactly one of
// delay, fadeOut or remove. Excess delay time never advances the next action.
pub(super) struct NoticeActions {
    pub elapsed: f32,
    pub alpha: f32,
    duration: f32,
    step: NoticeStep,
}

enum NoticeStep {
    Delay { fade: Option<f32> },
    Fade(Interp),
    Remove,
}

impl NoticeActions {
    pub fn delay(duration: f32, fade: Option<f32>) -> Self {
        Self {
            elapsed: 0.0,
            alpha: 1.0,
            duration,
            step: NoticeStep::Delay { fade },
        }
    }
    pub fn fade(duration: f32, interp: Interp) -> Self {
        Self {
            elapsed: 0.0,
            alpha: 1.0,
            duration,
            step: NoticeStep::Fade(interp),
        }
    }
    pub fn act(&mut self, delta: f32) -> bool {
        match self.step {
            NoticeStep::Delay { fade } => {
                if self.elapsed < self.duration {
                    self.elapsed += delta;
                    if self.elapsed < self.duration {
                        return true;
                    }
                }
                if let Some(seconds) = fade {
                    *self = Self::fade(seconds, Interp::FADE);
                } else {
                    self.step = NoticeStep::Remove;
                }
            }
            NoticeStep::Fade(interp) => {
                self.elapsed += delta;
                if self.elapsed >= self.duration {
                    self.alpha = 0.0;
                    self.step = NoticeStep::Remove;
                } else {
                    self.alpha = 1.0 - interp.apply(self.elapsed / self.duration);
                }
            }
            NoticeStep::Remove => return false,
        }
        true
    }
}

#[derive(Clone, Default)]
pub struct InfoFades(Rc<RefCell<Vec<InfoFade>>>);

impl InfoFades {
    pub(crate) fn show(&self, text: impl Into<String>, duration: f32, margin_top: f32) {
        self.0.borrow_mut().push(InfoFade {
            text: text.into(),
            actions: NoticeActions::fade(duration, Interp::FADE),
            margin_top,
        });
    }
    pub(super) fn update(&self, delta: f32) {
        self.0.borrow_mut().retain_mut(|info| info.actions.act(delta));
    }
    pub(super) fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        scene: Bounds,
        scale: f32,
    ) {
        for info in self.0.borrow().iter() {
            let text = bundle.resolve(&info.text);
            let width = metrics.width(text, FontKind::Outline, scale);
            let height = metrics.wrapped_height(text, FontKind::Outline, scale, f32::INFINITY);
            list.color = alpha(WHITE, info.actions.alpha);
            // Table.top centers the label; its individual lines remain left aligned.
            list.text(
                text,
                [
                    scene.x + (scene.width - width) / 2.0,
                    scene.y + scene.height - info.margin_top - 10.0 * scale - height / 2.0,
                ],
                scale,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
            list.reset();
        }
    }
}

struct InfoFade {
    text: String,
    actions: NoticeActions,
    margin_top: f32,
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
    InfoText(String),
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
    animation: f32,
    pane: Box<ScrollPane>,
}

impl Details {
    fn update(&mut self, delta: f32) {
        // Arc Collapser.CollapseAction changes by the preferred height over 0.4s.
        let step = delta / 0.4;
        self.animation = if self.expanded {
            (self.animation + step).min(1.0)
        } else {
            (self.animation - step).max(0.0)
        };
        self.pane.act(delta);
    }

    fn input(&mut self, event: &UiInput, pointer: [f32; 2], scroll_x: f32) {
        if !self.expanded {
            return;
        }
        match *event {
            UiInput::PointerDown => {
                self.pane.press(pointer, true);
            }
            UiInput::PointerMoved { x, y } => {
                self.pane.drag([x, y]);
            }
            UiInput::PointerUp => {
                self.pane.release(pointer);
            }
            UiInput::Scroll { amount } => self.pane.wheel(scroll_x, amount),
            _ => {}
        }
    }
}

struct Message {
    kind: MessageKind,
    text: String,
    ok: Bounds,
    fade: DialogFade,
}

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Ok,
    Details,
}

#[derive(Clone, Default)]
pub struct MessageDialogs(Rc<RefCell<MessageDialogState>>);

#[derive(Default)]
struct MessageDialogState {
    dialogs: Vec<Message>,
    pointer: [f32; 2],
    pressed: Option<Button>,
}

impl MessageDialogs {
    pub fn shown(&self) -> bool {
        !self.0.borrow().dialogs.is_empty()
    }
    pub(super) fn show(&self, text: String, kind: MessageKind) {
        let mut state = self.0.borrow_mut();
        state.pressed = None;
        state.dialogs.push(Message {
            kind,
            text,
            ok: Bounds::default(),
            fade: DialogFade::Queued,
        });
    }
    pub(crate) fn show_error_message(&self, text: String) {
        self.show(text, MessageKind::Error);
    }
    pub(crate) fn show_info(&self, text: String) {
        self.show(text, MessageKind::Info);
    }
    pub(crate) fn show_info_text(&self, title: String, text: String) {
        self.show(text, MessageKind::InfoText(title));
    }
    pub(crate) fn show_small(&self, title: String, text: String) {
        self.show(text, MessageKind::Small(title));
    }
    pub(crate) fn show_text(&self, title: String, text: String, align: i32) {
        self.show(text, MessageKind::Text { title, align });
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
        self.0.borrow_mut().dialogs.retain_mut(|dialog| {
            match &mut dialog.kind {
                MessageKind::MissingAssets(assets) => assets.update(delta_seconds),
                MessageKind::Exception(details) => details.update(delta_seconds),
                _ => {}
            }
            dialog.fade.act(delta_seconds);
            dialog.fade.visible()
        });
    }
    pub(super) fn input(&mut self, input: UiInput, scroll_x: f32) {
        let state = &mut *self.0.borrow_mut();
        let dialog = state.dialogs.last_mut().unwrap();
        if !dialog.fade.active() {
            return;
        }
        let [x, y] = state.pointer;
        match &mut dialog.kind {
            MessageKind::MissingAssets(assets) => assets.input(&input, state.pointer, scroll_x),
            MessageKind::Exception(details) => details.input(&input, state.pointer, scroll_x),
            _ => {}
        }
        match input {
            UiInput::PointerMoved { x, y } => state.pointer = [x, y],
            UiInput::KeyEscape
                if !matches!(dialog.kind, MessageKind::SerpuloRework | MessageKind::MissingAssets(_)) =>
            {
                dialog.fade.hide()
            }
            UiInput::KeyEnter if matches!(dialog.kind, MessageKind::Info) => dialog.fade.hide(),
            UiInput::PointerDown => state.pressed = dialog.hit(x, y),
            UiInput::PointerUp => {
                let hit = dialog.hit(x, y);
                if state.pressed.take() == hit {
                    match hit {
                        Some(Button::Ok) => dialog.fade.hide(),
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
        let state = &mut *self.0.borrow_mut();
        let count = state.dialogs.len();
        for (index, dialog) in state.dialogs.iter_mut().enumerate() {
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
                    dialog.ok = assets.draw(list, bundle, styles, metrics, content, scale, text, atlas);
                }
                MessageKind::Error | MessageKind::Exception(_) => {
                    style
                        .drawable("background")
                        .unwrap()
                        .draw(list, scene, scale, 1.0);
                    dialog.ok = draw_error(
                        list,
                        bundle,
                        styles,
                        atlas,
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
                .then(|| dialog.hit(state.pointer[0], state.pointer[1]))
                .flatten();
            let mut draw_button =
                |id: Button, bounds: Bounds, label: &str, style: &str, checked: bool| {
                    list.cursor_hit(bounds.rect(), super::fonts::Cursor::Hand);
                    let drawable = if hovered == Some(id) && state.pressed == Some(id) {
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
                        .drawable(drawable)
                        .unwrap()
                        .draw(list, bounds, scale, 1.0);
                    list.color = WHITE;
                    let icon = matches!(dialog.kind, MessageKind::SerpuloRework)
                        .then(|| super::fonts::icon_code("ok").unwrap());
                    draw_button_label(
                        list, bounds, icon, bundle.resolve(label), false, true, scale, metrics, atlas,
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
            dialog.fade.apply(list, start);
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
        MessageKind::InfoText(title) => (bundle.resolve(title), 400.0 * s, 15.0, 0.0, align::LEFT),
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
    styles: &Styles,
    atlas: &impl MenuAssetSource,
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
    let mut pane_bounds = Bounds::default();
    let mut pane_content = [0.0; 2];
    let pane_style = styles.get("defaultPane");
    if let MessageKind::Exception(details) = kind {
        // The details row is a Collapser containing an unwrapped label with
        // a 14-unit margin, not a wrapping label as in the main error message.
        height += 4.0 * s;
        details.pane.set_style(pane_style, atlas, s);
        pane_content = [
            metrics.width(&details.text, font, s) + 28.0 * s,
            metrics.wrapped_height(&details.text, font, s, f32::INFINITY) + 28.0 * s,
        ];
        let preferred = details.pane.preferred_size(pane_content);
        pane_bounds.width = preferred[0].min(content.width - 40.0 * s);
        pane_bounds.height = (details.animation * preferred[1])
            .min((content.height - line - 42.0 * s - height).max(0.0));
        height += pane_bounds.height;
    }
    // Dialog has an empty title above cont and an empty buttons row below.
    let top = content.y + (content.height - line + 6.0 * s + height) / 2.0;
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
        // Both columns expand equally around the pair of 180/110 px buttons.
        details.button = Bounds::new(cx - 148.0 * s, button_y, 180.0 * s, 50.0 * s);
        if pane_bounds.height > 1.0 {
            pane_bounds.x = cx - pane_bounds.width / 2.0;
            pane_bounds.y = top - height + 2.0 * s;
            let widget = details.pane.layout(pane_bounds, pane_content);
            list.push_clip(details.pane.area.rect());
            list.color = Color::LIGHT_GRAY;
            list.text(
                &details.text,
                [
                    widget.x + (widget.width - pane_content[0]) / 2.0 + 14.0 * s,
                    widget.y + widget.height / 2.0,
                ],
                s,
                0.0,
                align::LEFT,
                font,
            );
            list.pop_clip();
            details.pane.draw_bars(list, pane_style, s, WHITE);
        }
        Bounds::new(cx + 38.0 * s, button_y, 110.0 * s, 50.0 * s)
    } else {
        Bounds::new(cx - 60.0 * s, button_y, 120.0 * s, 50.0 * s)
    }
}
