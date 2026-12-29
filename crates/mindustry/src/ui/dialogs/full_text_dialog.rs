// Source: core/src/mindustry/ui/dialogs/FullTextDialog.java
use super::{
    base_dialog::{BaseDialogLayout, DialogFade, draw_dialog_button},
    network_widgets::DialogFrame,
};
use crate::{
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        menu_builder::MenuAssetSource,
    },
};

/// Full-screen wrapped text. The owning Ui registers its BaseDialog pause lifecycle.
#[derive(Default)]
pub struct FullTextDialog {
    pub shown: bool,
    pub title: String,
    pub text: String,
    frame: DialogFrame,
    scene: Bounds,
    layout: BaseDialogLayout,
    fade: DialogFade,
}

impl FullTextDialog {
    pub const SHOULD_PAUSE: bool = true;

    pub fn show(&mut self, title: impl Into<String>, text: impl Into<String>) {
        self.title = title.into();
        self.text = text.into();
        self.frame.pressed = None;
        self.shown = true;
        self.fade = DialogFade::Queued;
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.frame.pressed = None;
        self.fade.hide();
    }

    pub fn visible(&self) -> bool {
        self.fade.visible()
    }

    pub fn update(&mut self, delta_seconds: f32) {
        self.fade.act(delta_seconds);
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }

    pub fn prepare(
        &mut self,
        scene: Bounds,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
    ) {
        self.scene = scene;
        let s = self.frame.scale;
        let [left, right, top, bottom] = atlas.drawable_padding("window-empty").map(|v| v * s);
        let inner = Bounds::new(
            scene.x + left,
            scene.y + bottom,
            scene.width - left - right,
            scene.height - top - bottom,
        );
        let title = bundle.resolve(&self.title);
        let height = metrics.wrapped_height(title, FontKind::Default, s, f32::INFINITY);
        self.layout = BaseDialogLayout::new(inner, Some(height), s);
    }

    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
        if !self.shown {
            return Vec::new();
        }
        let close = self.layout.close;
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => self.frame.pressed = self.frame.hits([(0, close, true)]),
            UiInput::PointerUp => {
                if self.frame.pressed.take() == Some(0)
                    && self.frame.hits([(0, close, true)]) == Some(0)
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
        atlas: &impl MenuAssetSource,
    ) {
        let start = list.commands.len();
        let s = self.frame.scale;
        let style = styles.get("defaultDialog");
        let stage = Bounds::new(0.0, 0.0, self.frame.width, self.frame.height);
        style
            .drawable("stageBackground")
            .unwrap()
            .draw(list, stage, s, 1.0);
        style
            .drawable("background")
            .unwrap()
            .draw(list, self.scene, s, 1.0);
        self.layout
            .draw_title(list, styles, bundle.resolve(&self.title), metrics);
        let cont = self.layout.cont;
        list.color = WHITE;
        list.text_wrapped(
            bundle.resolve(&self.text),
            [cont.x + cont.width / 2.0, cont.y + cont.height / 2.0],
            cont.width - 6.0 * s,
            s,
            align::CENTER,
            FontKind::Default,
        );
        draw_dialog_button(
            &self.frame,
            list,
            styles,
            bundle,
            metrics,
            atlas,
            0,
            self.layout.close,
            "@back",
            Some("left"),
        );
        self.fade.apply(list, start);
        list.reset();
    }
}
