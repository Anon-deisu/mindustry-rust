// Source: core/src/mindustry/core/UI.java (showErrorMessage, showException, showInfo, showText, showInfoFade)
use super::{
    Bundle, Styles, UiAction, UiInput,
    dialogs::full_text_dialog::label_text,
    element::{Bounds, TextMetrics, WHITE, rgba},
};
use crate::{
    arc::scene::ui::{
        scroll_pane::ScrollPane,
        text_area::TextArea,
        text_field::{TextFieldInput, TextFieldKey},
    },
    graphics::draw::{DrawList, FontKind, align},
};

pub struct InfoFade {
    pub text: String,
    pub duration: f32,
    pub elapsed: f32,
}
impl InfoFade {
    pub fn new(text: impl Into<String>, duration: f32) -> Self {
        Self {
            text: text.into(),
            duration,
            elapsed: 0.0,
        }
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, viewport: [f32; 2], scale: f32) {
        let p = (self.elapsed / self.duration).clamp(0.0, 1.0);
        let fade = p * p * p * (p * (p * 6.0 - 15.0) + 10.0);
        list.color = crate::arc::graphics::Color {
            a: 1.0 - fade,
            ..WHITE
        };
        list.text(
            bundle.resolve(&self.text),
            [viewport[0] / 2.0, viewport[1] - 10.0 * scale],
            scale,
            0.0,
            align::CENTER | align::TOP,
            FontKind::Outline,
        );
        list.reset();
    }
}

#[derive(Default)]
struct ExceptionDetails {
    pending: Option<String>,
    expanded: bool,
    panel: Bounds,
    scroll: ScrollPane,
    area: TextArea,
    summary_height: f32,
}

impl ExceptionDetails {
    fn prepare(&mut self, summary: &str, width: f32, height: f32, s: f32, metrics: &impl TextMetrics) {
        self.summary_height = metrics.wrapped_height(summary, FontKind::Default, s, width - 30.0 * s);
        let free_height = height - self.summary_height - 122.0 * s;
        if !self.expanded {
            self.panel = Bounds::new(0.0, free_height / 2.0, 0.0, 0.0);
            return;
        }

        // The original pane contains a label. Use TextArea's literal layout and selection
        // without a field background, caret, text input or native keyboard focus.
        let margin = 14.0 * s;
        let panel_width = width - 34.0 * s;
        let area = &mut self.area;
        area.scale = s;
        area.bounds.width = panel_width - 2.0 * margin;
        if let Some(text) = self.pending.take() {
            area.only_font_chars = false;
            area.style.font_color = rgba(0xbfbfbfff);
            area.set_text(&text, metrics);
        } else {
            area.prepare(metrics);
        }
        let line = metrics.text_field_layout(&[], area.style.font, s).line_height;
        area.bounds.height = (area.lines() as f32 * line).ceil();
        let body_height = area.bounds.height + 2.0 * margin;
        let panel_height = body_height.min((free_height - 30.0 * s).max(0.0));
        self.panel = Bounds::new(
            17.0 * s,
            (free_height - panel_height) / 2.0,
            panel_width,
            panel_height,
        );
        self.scroll.layout(panel_width, panel_height, [panel_width, body_height]);
        self.scroll.set_scroll(1, self.scroll.amount[1]);
        self.scroll.update_visual_scroll();
        area.bounds.x = self.panel.x + margin;
        area.bounds.y = self.panel.y + self.scroll.widget_position()[1] + margin;
        area.prepare(metrics);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Details,
    Ok,
}

#[derive(Default)]
struct LanguageRestart {
    panel: Bounds,
    label_y: f32,
}

#[derive(Default)]
struct TextDialog {
    title: String,
    alignment: i32,
    panel: Bounds,
    body_height: f32,
    title_height: f32,
}

#[derive(Default)]
pub struct ErrorMessage {
    pub text: Option<String>,
    pub info: bool,
    width: f32,
    height: f32,
    scale: f32,
    pub(super) pointer: [f32; 2],
    pressed: Option<Button>,
    exception: Option<ExceptionDetails>,
    language_restart: Option<LanguageRestart>,
    text_dialog: Option<TextDialog>,
}
impl ErrorMessage {
    pub(crate) fn show(&mut self, text: String, info: bool) {
        self.text = Some(text);
        self.info = info;
        self.pressed = None;
        self.exception = None;
        self.language_restart = None;
        self.text_dialog = None;
    }
    pub fn show_text(&mut self, title: impl Into<String>, text: impl Into<String>, alignment: i32) {
        self.show(text.into(), true);
        self.text_dialog = Some(TextDialog {
            title: title.into(),
            alignment,
            ..Default::default()
        });
    }
    pub(super) fn show_language_restart(&mut self, pointer: [f32; 2]) {
        self.show("@language.restart".into(), true);
        self.pointer = pointer;
        self.language_restart = Some(LanguageRestart::default());
    }
    pub(super) fn show_exception(&mut self, title: &str, error: &(dyn std::error::Error + 'static)) {
        self.show(format!("{title}\n[lightgray]({error})"), false);
        let mut details = format!("{error:#?}");
        let mut cause = error.source();
        while let Some(source) = cause {
            details.push_str(&format!("\n{source:#?}"));
            cause = source.source();
        }
        self.exception = Some(ExceptionDetails {
            pending: Some(details),
            ..Default::default()
        });
    }
    fn close(&mut self) {
        self.text = None;
        self.exception = None;
        self.language_restart = None;
        self.text_dialog = None;
        self.pressed = None;
    }
    pub fn details_expanded(&self) -> bool {
        self.exception.as_ref().is_some_and(|details| details.expanded)
    }
    pub(super) fn prepare(&mut self, metrics: &impl TextMetrics, bundle: &Bundle) {
        if let Some(restart) = &mut self.language_restart {
            let s = self.scale;
            let label = bundle.resolve(self.text.as_deref().unwrap());
            let body = metrics.wrapped_height(label, FontKind::Default, s, 400.0 * s);
            let title = metrics.line_height(FontKind::Default, s);
            // UI.showInfo packs an empty title, a 15-margin content table
            // and a 50-high OK button padded by 4 inside Dialog's cells.
            let width = (400.0 + 30.0 + 12.0 + 8.0) * s;
            let height = title + body + (42.0 + 64.0 + 4.0) * s;
            restart.panel = Bounds::new(
                ((self.width - width) / 2.0).round(), ((self.height - height) / 2.0).round(),
                width, height,
            );
            restart.label_y = restart.panel.y + 87.0 * s + body / 2.0;
        }
        if let Some(dialog) = &mut self.text_dialog {
            let s = self.scale;
            let body = label_text(self.text.as_deref().unwrap(), bundle);
            dialog.body_height = metrics.wrapped_height(body, FontKind::Default, s, 400.0 * s);
            dialog.title_height = metrics.line_height(FontKind::Default, s);
            // Dialog packs a title, a 4-high rule padded by 2, the label and the OK row.
            let width = (400.0 + 6.0 + 6.0 + 8.0) * s;
            let height = dialog.title_height + dialog.body_height + (20.0 + 64.0 + 4.0) * s;
            dialog.panel = Bounds::new(
                ((self.width - width) / 2.0).round(),
                ((self.height - height) / 2.0).round(),
                width,
                height,
            );
        }
        if let Some(details) = &mut self.exception {
            details.prepare(self.text.as_deref().unwrap(), self.width, self.height, self.scale, metrics);
        }
    }
    pub fn input_details(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> Option<UiAction> {
        let details = self.exception.as_mut().unwrap();
        let inside = details.panel.contains(self.pointer[0], self.pointer[1]);
        let area = &mut details.area;
        match event {
            UiInput::PointerMoved { .. } | UiInput::PointerUp => {
                area.input(event, metrics);
            }
            UiInput::PointerDown if inside => {
                let [x, y] = self.pointer;
                area.input(&UiInput::PointerMoved { x, y }, metrics);
                area.input(event, metrics);
            }
            UiInput::Scroll { amount } if inside => {
                details.scroll.wheel(0.0, *amount);
            }
            UiInput::SelectAll => area.select_all(),
            UiInput::TextField(TextFieldInput::KeyDown {
                key: TextFieldKey::A | TextFieldKey::C | TextFieldKey::Insert,
                modifiers,
            }) if (modifiers.control || (area.mac && modifiers.command)) && !modifiers.alt => {
                return area.input(event, metrics).commands.into_iter()
                    .next().map(UiAction::TextFieldCommand);
            }
            _ => {}
        }
        None
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    fn packed_panel(&self) -> Option<Bounds> {
        self.text_dialog
            .as_ref()
            .map(|dialog| dialog.panel)
            .or_else(|| self.language_restart.as_ref().map(|restart| restart.panel))
    }
    fn button(&self, button: Button) -> Bounds {
        if let Some(panel) = self.packed_panel() {
            return Bounds::new(
                panel.x + (panel.width - 110.0 * self.scale) / 2.0,
                panel.y + 9.0 * self.scale,
                110.0 * self.scale,
                50.0 * self.scale,
            );
        }
        if let Some(details) = &self.exception {
            let (offset, width) = match button {
                Button::Details => (-145.0, 180.0),
                Button::Ok => (35.0, 110.0),
            };
            return Bounds::new(
                self.width / 2.0 + offset * self.scale,
                details.panel.y + details.panel.height + 2.0 * self.scale,
                width * self.scale,
                50.0 * self.scale,
            );
        }
        let width = if self.info { 110.0 } else { 120.0 };
        Bounds::new(
            self.width / 2.0 - width / 2.0 * self.scale,
            self.height / 2.0 - 95.0 * self.scale,
            width * self.scale,
            50.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<Button> {
        let [x, y] = self.pointer;
        if self.button(Button::Ok).contains(x, y) {
            Some(Button::Ok)
        } else if self.exception.is_some() && self.button(Button::Details).contains(x, y) {
            Some(Button::Details)
        } else {
            None
        }
    }
    pub fn input(&mut self, input: UiInput, clicked: &mut bool) {
        match input {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => self.close(),
            UiInput::KeyEnter | UiInput::KeyShiftEnter if self.language_restart.is_some() => self.close(),
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    *clicked |= pressed.is_some();
                    match pressed {
                        Some(Button::Ok) => self.close(),
                        Some(Button::Details) => {
                            let details = self.exception.as_mut().unwrap();
                            details.expanded = !details.expanded;
                            details.area.set_focused(details.expanded);
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let Some(text) = &self.text else {
            return;
        };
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
        if let Some(panel) = self.packed_panel() {
            list.color = WHITE;
            list.nine_patch("window-empty", panel.rect(), self.scale);
        } else if self.info {
            list.color = WHITE;
            list.nine_patch(
                "window-empty",
                [
                    self.width / 2.0 - 215.0 * self.scale,
                    self.height / 2.0 - 110.0 * self.scale,
                    430.0 * self.scale,
                    200.0 * self.scale,
                ],
                self.scale,
            );
        }
        let center_y = match &self.exception {
            Some(details) => self.button(Button::Ok).y + details.summary_height + 42.0 * self.scale,
            None => self.height / 2.0,
        };
        if !self.info {
            list.color = WHITE;
            list.text(
                bundle.resolve("@error.title"),
                [self.width / 2.0, center_y + 65.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.color = rgba(0xff341cff);
            list.rect(
                self.width / 2.0 - 150.0 * self.scale,
                center_y + 43.0 * self.scale,
                300.0 * self.scale,
                4.0 * self.scale,
            );
        }
        let (label, position, alignment) = if let Some(dialog) = &self.text_dialog {
            let s = self.scale;
            let panel = dialog.panel;
            let center = panel.x + panel.width / 2.0;
            let left = center - 200.0 * s;
            let body_y = panel.y + 72.0 * s;
            list.color = crate::graphics::Pal::ACCENT;
            list.text(
                label_text(&dialog.title, bundle),
                [
                    panel.x + 4.0 * s,
                    panel.y + panel.height - 2.0 * s - dialog.title_height / 2.0,
                ],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.rect(left, body_y + dialog.body_height + 5.0 * s, 400.0 * s, 4.0 * s);
            let x = if dialog.alignment == align::LEFT { left } else { center };
            (
                label_text(text, bundle),
                [x, body_y + dialog.body_height / 2.0],
                dialog.alignment,
            )
        } else if let Some(restart) = &self.language_restart {
            (bundle.resolve(text), [self.width / 2.0, restart.label_y], align::CENTER)
        } else {
            (
                bundle.resolve(text),
                [self.width / 2.0, center_y + 15.0 * self.scale],
                align::CENTER | align::TOP,
            )
        };
        list.color = WHITE;
        list.text_wrapped(
            label,
            position,
            if self.info {
                400.0 * self.scale
            } else {
                self.width - 30.0 * self.scale
            },
            self.scale,
            alignment,
            FontKind::Default,
        );
        if self.exception.is_some() {
            self.draw_button(list, bundle, styles, Button::Details);
        }
        self.draw_button(list, bundle, styles, Button::Ok);
        list.reset();
    }
    fn draw_button(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, id: Button) {
        let button = self.button(id);
        let (style, label) = match id {
            Button::Details => ("togglet", "@details"),
            Button::Ok => ("defaultt", "@ok"),
        };
        let state = if self.pressed == Some(id) {
            "down"
        } else if id == Button::Details && self.details_expanded() {
            "checked"
        } else if button.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get(style)
            .drawable(state)
            .unwrap()
            .draw(list, button, self.scale, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve(label),
            [button.x + button.width / 2.0, button.y + button.height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    pub(super) fn draw_details(&mut self, list: &mut DrawList, styles: &Styles, metrics: &impl TextMetrics) {
        if let Some(details) = &mut self.exception && details.expanded {
            details.area.style.selection = styles.get("areaField").drawable("selection").cloned();
            list.push_clip(details.panel.rect());
            details.area.draw(list, metrics, 1.0);
            list.pop_clip();
            list.reset();
        }
    }
}
