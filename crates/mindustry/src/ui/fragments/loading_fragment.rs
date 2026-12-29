// Source: core/src/mindustry/ui/fragments/LoadingFragment.java
use crate::ui::{
    Bundle, Styles, UiInput,
    bar::Bar,
    element::{Bounds, TextMetrics, WHITE, alpha},
    fonts::Cursor,
    menu_builder::MenuAssetSource,
    warning_bar::WarningBar,
};
use crate::{
    arc::{graphics::Color, util::Time},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    input::Key,
};

pub struct LoadingFragment {
    visible: bool,
    touchable: bool,
    label: String,
    label_color: Color,
    alpha: f32,
    fading: Option<(f32, f32)>,
    progress_value: f32,
    progress: Option<Box<dyn FnMut() -> f32>>,
    showing_progress: bool,
    cancel: Option<Box<dyn FnMut()>>,
    bar: Bar,
    warning: WarningBar,
    stage: Bounds,
    scale: f32,
    delta_ticks: f32,
    warnings: [Bounds; 2],
    label_bounds: Bounds,
    progress_bounds: Bounds,
    button_bounds: Bounds,
    pointer: [f32; 2],
    pressed: bool,
    visual_pressed_until: i64,
}
impl Default for LoadingFragment {
    fn default() -> Self {
        Self {
            visible: false,
            touchable: true,
            label: "@loading".into(),
            label_color: WHITE,
            alpha: 1.0,
            fading: None,
            progress_value: 0.0,
            progress: None,
            showing_progress: false,
            cancel: None,
            bar: Bar::new("", Pal::ACCENT, 0.0),
            warning: WarningBar::default(),
            stage: Bounds::default(),
            scale: 1.0,
            delta_ticks: 0.0,
            warnings: [Bounds::default(); 2],
            label_bounds: Bounds::default(),
            progress_bounds: Bounds::default(),
            button_bounds: Bounds::default(),
            pointer: [0.0; 2],
            pressed: false,
            visual_pressed_until: 0,
        }
    }
}
impl LoadingFragment {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.stage = Bounds::new(0.0, 0.0, width, height);
        self.scale = scale;
    }
    pub fn shown(&self) -> bool {
        self.visible
    }
    pub fn captures_input(&self) -> bool {
        self.visible && self.touchable
    }
    pub fn showing_progress(&self) -> bool {
        self.showing_progress
    }
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.label = text.into();
    }
    pub fn set_text_color(&mut self, text: impl Into<String>, color: Color) {
        self.label = text.into();
        self.label_color = color;
    }
    pub fn set_progress_provider(&mut self, progress: impl FnMut() -> f32 + 'static) {
        self.progress = Some(Box::new(progress));
        self.bar.reset(0.0);
        self.showing_progress = true;
        let value = self.sample_progress();
        self.bar
            .set(format!("{}%", (value * 100.0) as i32), value, Pal::ACCENT);
    }
    fn sample_progress(&mut self) -> f32 {
        match &mut self.progress {
            Some(provider) => provider(),
            None => self.progress_value,
        }
    }
    pub fn set_progress(&mut self, progress: f32) {
        self.progress_value = progress;
        if !self.showing_progress {
            self.show_progress_bar();
        }
    }
    pub fn show_progress_bar(&mut self) {
        if !self.showing_progress {
            self.progress = None;
            self.bar.reset(0.0);
            self.showing_progress = true;
            self.bar.set(
                format!("{}%", (self.progress_value * 100.0) as i32),
                self.progress_value,
                Pal::ACCENT,
            );
        }
    }
    pub fn snap_progress(&mut self) {
        let value = self.sample_progress();
        self.bar.snap(value);
    }
    pub fn set_button(&mut self, listener: impl FnMut() + 'static) {
        self.cancel = Some(Box::new(listener));
    }
    /// LoadingFragment.setButton requests the keyboard until hide or a new show.
    pub fn cancel_focused(&self) -> bool {
        self.captures_input() && self.cancel.is_some()
    }
    pub fn show(&mut self, text: impl Into<String>) {
        self.pressed = false;
        self.visual_pressed_until = 0;
        self.cancel = None;
        self.showing_progress = false;
        self.fading = None;
        self.touchable = true;
        self.label_color = WHITE;
        self.label = text.into();
        self.visible = true;
        self.alpha = 1.0;
    }
    pub fn hide(&mut self) {
        self.fading = Some((0.0, self.alpha));
        self.pressed = false;
        self.cancel = None;
        self.touchable = false;
    }
    pub fn update(&mut self, delta_seconds: f32) {
        self.delta_ticks = delta_seconds * 60.0;
        if let Some((elapsed, start)) = &mut self.fading {
            *elapsed += delta_seconds;
            let percent = (*elapsed / 0.5).min(1.0);
            self.alpha = *start * (1.0 - percent);
            if percent == 1.0 {
                self.visible = false;
                self.fading = None;
            }
        }
    }
    pub fn input(&mut self, event: UiInput) {
        if !self.captures_input() {
            return;
        }
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => {
                self.pressed = self.cancel.is_some()
                    && self
                        .button_bounds
                        .contains(self.pointer[0], self.pointer[1]);
                if self.pressed {
                    self.visual_pressed_until = Time::millis() + 100;
                }
            }
            UiInput::PointerUp => {
                let click = self.pressed
                    && self
                        .button_bounds
                        .contains(self.pointer[0], self.pointer[1]);
                self.pressed = false;
                if click {
                    if let Some(cancel) = &mut self.cancel {
                        cancel();
                    }
                }
            }
            UiInput::KeyEscape | UiInput::KeyBindingEvent(Key::Back | Key::Escape) => {
                if let Some(cancel) = &mut self.cancel {
                    cancel();
                }
            }
            _ => {}
        }
    }
    pub fn prepare(&mut self, scene: Bounds, bundle: &Bundle, metrics: &impl TextMetrics) {
        let label = super::hud_fragment::label_text(bundle, &self.label);
        let scale = self.scale;
        let label_height = metrics.wrapped_height(label, FontKind::Outline, scale, 0.0);
        // Table retains invisible rows and adds both cells' padding: 3 below
        // the progress bar, then 20 above the button. Round from the top.
        let width = scene.width;
        let height = scene.height;
        let top = (height - 360.0 * scale - label_height) / 2.0;
        let row = |offset: f32, row_width: f32, row_height: f32| {
            Bounds::new(
                scene.x + ((width - row_width) / 2.0).round(),
                scene.y + height - (top + offset).round() - row_height.round(),
                row_width.round(),
                row_height.round(),
            )
        };
        let label_width = metrics.width(label, FontKind::Outline, scale);
        let table_width = width.max(506.0 * scale).max(label_width + 20.0 * scale);
        self.warnings = [
            row(133.0 * scale, table_width, 24.0 * scale),
            row(177.0 * scale + label_height, table_width, 24.0 * scale),
        ];
        self.label_bounds = row(167.0 * scale, label_width, label_height);
        self.progress_bounds = row(207.0 * scale + label_height, 500.0 * scale, 40.0 * scale);
        self.button_bounds = row(270.0 * scale + label_height, 250.0 * scale, 70.0 * scale);
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
    ) {
        if !self.visible {
            return;
        }
        list.z = crate::graphics::Layer::MAX + 1.0;
        styles.drawables["black8"].draw(list, self.stage, self.scale, self.alpha);
        if self.touchable {
            list.cursor_hit(self.stage.rect(), Cursor::Arrow);
        }
        let label = super::hud_fragment::label_text(bundle, &self.label);
        self.warning
            .draw(list, self.warnings[0], self.alpha, self.scale);
        let label_bounds = self.label_bounds;
        list.color = alpha(self.label_color, self.label_color.a * self.alpha);
        list.text(
            label,
            [label_bounds.x, label_bounds.y + label_bounds.height / 2.0],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Outline,
        );
        self.warning
            .draw(list, self.warnings[1], self.alpha, self.scale);
        if self.showing_progress {
            let progress = self.sample_progress();
            self.bar.name = format!("{}%", (progress * 100.0) as i32);
            self.bar.draw(
                list,
                self.progress_bounds,
                progress,
                self.delta_ticks,
                self.alpha,
                self.scale,
                atlas.region("bar-top").width,
            );
        }
        if self.cancel.is_some() {
            let over = self
                .button_bounds
                .contains(self.pointer[0], self.pointer[1]);
            let background = if (self.pressed && over) || self.visual_pressed_until > Time::millis()
            {
                "down"
            } else if over {
                "over"
            } else {
                "up"
            };
            styles.get("defaultt").drawable(background).unwrap().draw(
                list,
                self.button_bounds,
                self.scale,
                self.alpha,
            );
            list.color = alpha(WHITE, self.alpha);
            let [left, right, top, bottom] =
                atlas.drawable_padding("button").map(|pad| pad * self.scale);
            list.text(
                bundle.resolve("@cancel"),
                [
                    self.button_bounds.x + (self.button_bounds.width + left - right) / 2.0,
                    self.button_bounds.y + (self.button_bounds.height + bottom - top) / 2.0,
                ],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
