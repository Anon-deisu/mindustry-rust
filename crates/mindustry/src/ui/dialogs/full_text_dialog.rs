// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/FullTextDialog.java
// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/BaseDialog.java
use super::network_widgets::DialogFrame;
use crate::{
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
    },
};

/// Full-screen wrapped text. The owning Ui registers its BaseDialog pause lifecycle.
#[derive(Default)]
pub struct FullTextDialog {
    pub shown: bool,
    pub title: String,
    pub text: String,
    frame: DialogFrame,
}

impl FullTextDialog {
    pub const SHOULD_PAUSE: bool = true;

    pub fn show(&mut self, title: impl Into<String>, text: impl Into<String>) {
        self.title = title.into();
        self.text = text.into();
        self.frame.pressed = None;
        self.shown = true;
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.frame.pressed = None;
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }

    fn close_button(&self) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            (self.frame.width - 210.0 * s) / 2.0,
            8.0 * s,
            210.0 * s,
            64.0 * s,
        )
    }

    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits([(0, self.close_button(), true)]);
            }
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if pressed == Some(0)
                    && self.frame.hits([(0, self.close_button(), true)]) == Some(0)
                {
                    self.hide();
                }
            }
            UiInput::KeyEscape => self.hide(),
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
    ) {
        self.frame.background(list, bundle, styles, "");
        let s = self.frame.scale;
        list.color = Pal::ACCENT;
        list.text(
            label_text(&self.title, bundle),
            [self.frame.width / 2.0, self.frame.height - 30.0 * s],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let content = Bounds::new(
            12.0 * s,
            80.0 * s,
            self.frame.width - 24.0 * s,
            self.frame.height - 142.0 * s,
        );
        let text = label_text(&self.text, bundle);
        let height = metrics.wrapped_height(text, FontKind::Default, s, content.width);
        list.color = WHITE;
        list.text_wrapped(
            text,
            [
                content.x + content.width / 2.0,
                content.y + (content.height + height) / 2.0,
            ],
            content.width,
            s,
            align::TOP | align::CENTER,
            FontKind::Default,
        );
        let button = self.close_button();
        self.frame.button(list, bundle, styles, 0, button, "", true);
        let label = bundle.resolve("@back");
        let label_width = metrics.width(label, FontKind::Default, s);
        let center_x = button.x + button.width / 2.0;
        let center_y = button.y + button.height / 2.0;
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            icon_code("left").unwrap(),
            [center_x - label_width / 2.0 - 2.0 * s, center_y],
        );
        list.text(
            label,
            [center_x + 18.0 * s, center_y],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.reset();
    }
}

/// Arc Label.setText localizes both prefixes, retaining the supplied text when
/// its key is absent. FullTextDialog accepts arbitrary server/map text.
pub(crate) fn label_text<'a>(text: &'a str, bundle: &'a Bundle) -> &'a str {
    match text.strip_prefix('@').or_else(|| text.strip_prefix('$')) {
        Some(key) => bundle.get(key).unwrap_or(text),
        None => text,
    }
}
