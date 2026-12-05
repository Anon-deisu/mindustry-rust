// Source: core/src/mindustry/ui/fragments/LoadingFragment.java
use crate::ui::{
    Bundle, Styles, UiInput,
    bar::Bar,
    element::{Bounds, TextMetrics, WHITE, alpha},
    warning_bar::WarningBar,
};
use crate::{
    arc::graphics::Color,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, RegionSource, align},
    },
};

use std::{cell::RefCell, rc::Rc};

/// Clones retain the one loading UI owner for application-posted actions.
#[derive(Clone)]
pub struct LoadingFragment {
    state: Rc<RefCell<LoadingState>>,
}

struct LoadingState {
    visible: bool,
    touchable: bool,
    label: String,
    label_color: Color,
    alpha: f32,
    fading: Option<(f32, f32)>,
    progress_value: f32,
    progress: Option<Rc<dyn Fn() -> f32>>,
    showing_progress: bool,
    cancel: Option<Rc<dyn Fn()>>,
    button_visible: bool,
    bar: Bar,
    warning: WarningBar,
    width: f32,
    height: f32,
    scale: f32,
    delta_ticks: f32,
    button_bounds: Bounds,
    pointer: [f32; 2],
    pressed: bool,
}
impl Default for LoadingState {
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
            button_visible: false,
            bar: Bar::new("", Pal::ACCENT, 0.0),
            warning: WarningBar::default(),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            delta_ticks: 0.0,
            button_bounds: Bounds::default(),
            pointer: [0.0; 2],
            pressed: false,
        }
    }
}
impl LoadingState {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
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
    pub fn show(&mut self, text: impl Into<String>) {
        self.button_visible = false;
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
        self.button_visible = false;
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
    fn draw_prefix(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) -> Option<(Bounds, bool)> {
        if !self.visible {
            return None;
        }
        list.z = crate::graphics::Layer::MAX + 1.0;
        styles.drawables["black8"].draw(
            list,
            Bounds::new(0.0, 0.0, self.width, self.height),
            self.scale,
            self.alpha,
        );
        let label_height = metrics.line_height(FontKind::Outline, self.scale);
        // Fixed source Table rows, with adjacent cell padding collapsed by Table.layout.
        let top = self.height / 2.0 + (357.0 * self.scale + label_height) / 2.0;
        let upper = top - (133.0 + 24.0) * self.scale;
        self.warning.draw(
            list,
            Bounds::new(0.0, upper, self.width, 24.0 * self.scale),
            self.alpha,
            self.scale,
        );
        let label_y = upper - 10.0 * self.scale - label_height / 2.0;
        list.color = alpha(self.label_color, self.alpha);
        list.text(
            bundle.resolve(&self.label),
            [self.width / 2.0, label_y],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Outline,
        );
        let lower = upper - 20.0 * self.scale - label_height - 24.0 * self.scale;
        self.warning.draw(
            list,
            Bounds::new(0.0, lower, self.width, 24.0 * self.scale),
            self.alpha,
            self.scale,
        );
        let progress_bounds = Bounds::new(
            self.width / 2.0 - 250.0 * self.scale,
            lower - 46.0 * self.scale,
            500.0 * self.scale,
            40.0 * self.scale,
        );
        Some((progress_bounds, self.showing_progress))
    }
    fn draw_suffix(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        atlas: &impl RegionSource,
        progress_bounds: Bounds,
        progress: Option<f32>,
    ) {
        if let Some(progress) = progress {
            self.bar.name = format!("{}%", (progress * 100.0) as i32);
            self.bar.draw(
                list,
                progress_bounds,
                progress,
                self.delta_ticks,
                self.alpha,
                self.scale,
                atlas.region("bar-top").width,
            );
        }
        self.button_bounds = Bounds::new(
            self.width / 2.0 - 125.0 * self.scale,
            progress_bounds.y - 90.0 * self.scale,
            250.0 * self.scale,
            70.0 * self.scale,
        );
        if self.button_visible {
            styles
                .get("defaultt")
                .drawable(if self.pressed {
                    "down"
                } else if self
                    .button_bounds
                    .contains(self.pointer[0], self.pointer[1])
                {
                    "over"
                } else {
                    "up"
                })
                .unwrap()
                .draw(list, self.button_bounds, self.scale, self.alpha);
            list.color = alpha(WHITE, self.alpha);
            list.text(
                bundle.resolve("@cancel"),
                [self.width / 2.0, self.button_bounds.y + 35.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}

impl Default for LoadingFragment {
    fn default() -> Self {
        Self { state: Rc::new(RefCell::new(LoadingState::default())) }
    }
}

impl LoadingFragment {
    pub fn resize(&self, width: f32, height: f32, scale: f32) {
        self.state.borrow_mut().resize(width, height, scale);
    }
    pub fn shown(&self) -> bool {
        self.state.borrow().shown()
    }
    pub fn captures_input(&self) -> bool {
        self.state.borrow().captures_input()
    }
    pub fn showing_progress(&self) -> bool {
        self.state.borrow().showing_progress()
    }
    pub fn set_text(&self, text: impl Into<String>) {
        let text = text.into();
        self.state.borrow_mut().set_text(text);
    }
    pub fn set_text_color(&self, text: impl Into<String>, color: Color) {
        let text = text.into();
        self.state.borrow_mut().set_text_color(text, color);
    }
    pub fn set_progress_provider(&self, progress: impl Fn() -> f32 + 'static) {
        {
            let mut state = self.state.borrow_mut();
            state.progress = Some(Rc::new(progress));
            state.bar.reset(0.0);
            state.showing_progress = true;
        }
        let value = self.sample_progress();
        self.state.borrow_mut().bar
            .set(format!("{}%", (value * 100.0) as i32), value, Pal::ACCENT);
    }
    fn sample_progress(&self) -> f32 {
        let (provider, value) = {
            let state = self.state.borrow();
            (state.progress.clone(), state.progress_value)
        };
        match provider {
            Some(provider) => provider(),
            None => value,
        }
    }
    pub fn set_progress(&self, progress: f32) {
        self.state.borrow_mut().set_progress(progress);
    }
    pub fn show_progress_bar(&self) {
        self.state.borrow_mut().show_progress_bar();
    }
    pub fn snap_progress(&self) {
        let value = self.sample_progress();
        self.state.borrow_mut().bar.snap(value);
    }
    pub fn set_button(&self, listener: impl Fn() + 'static) {
        let mut state = self.state.borrow_mut();
        state.button_visible = true;
        state.cancel = Some(Rc::new(listener));
    }
    pub fn show(&self, text: impl Into<String>) {
        let text = text.into();
        self.state.borrow_mut().show(text);
    }
    pub fn hide(&self) {
        self.state.borrow_mut().hide();
    }
    pub fn update(&self, delta_seconds: f32) {
        self.state.borrow_mut().update(delta_seconds);
    }
    pub fn input(&self, event: UiInput) {
        let cancel = {
            let mut state = self.state.borrow_mut();
            if !state.captures_input() {
                return;
            }
            match event {
                UiInput::PointerMoved { x, y } => {
                    state.pointer = [x, y];
                    None
                }
                UiInput::PointerDown => {
                    state.pressed = state.button_visible
                        && state.button_bounds.contains(state.pointer[0], state.pointer[1]);
                    None
                }
                UiInput::PointerUp => {
                    let click = state.pressed
                        && state.button_bounds.contains(state.pointer[0], state.pointer[1]);
                    state.pressed = false;
                    if click { state.cancel.clone() } else { None }
                }
                UiInput::KeyEscape if state.button_visible => state.cancel.clone(),
                _ => None,
            }
        };
        if let Some(cancel) = cancel {
            cancel();
        }
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        atlas: &impl RegionSource,
        metrics: &impl TextMetrics,
    ) {
        let prefix = self.state.borrow_mut().draw_prefix(list, bundle, styles, metrics);
        let Some((progress_bounds, showing_progress)) = prefix else {
            return;
        };
        let progress = showing_progress.then(|| self.sample_progress());
        self.state.borrow_mut().draw_suffix(
            list, bundle, styles, atlas, progress_bounds, progress,
        );
    }
}
