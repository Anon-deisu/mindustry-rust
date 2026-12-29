// Source: core/src/mindustry/ui/dialogs/ModsDialog.java:461-485
//! The owning mod's unlockable-content grid; definitions remain in the canonical registry.
use super::{
    database_context::DatabaseContext,
    network_widgets::{ContentTooltips, DialogFrame},
    settings_menu_dialog::SettingsScroll,
};
use crate::{
    arc::graphics::Color,
    ctype::{ContentKey, ContentValue, ModOrigin},
    arc::scene::ui::tooltip::TooltipTarget,
    graphics::draw::DrawList,
    modding::LoadedMod,
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics},
    },
};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct ModContentDialog {
    pub shown: bool,
    frame: DialogFrame,
    title: String,
    contents: Vec<ContentValue>,
    brightness: Vec<Color>,
    pub(super) scroll: SettingsScroll,
    tooltips: ContentTooltips,
}

impl ModContentDialog {
    /// Both the details button and its grid use exactly the same visibility predicate.
    fn owner(context: &DatabaseContext<'_>, key: ContentKey) -> Option<String> {
        match &context.content(key).minfo.origin {
            Some(ModOrigin::Mod { name, .. }) if !context.hidden(key) => Some(name.clone()),
            _ => None,
        }
    }

    pub fn content_counts(context: &DatabaseContext<'_>) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for key in context.keys() {
            if let Some(name) = Self::owner(context, key) {
                *counts.entry(name).or_insert(0) += 1;
            }
        }
        counts
    }

    pub fn show(&mut self, loaded: &LoadedMod, context: &DatabaseContext<'_>) {
        self.title = loaded.meta.display_name.as_ref().unwrap().clone();
        self.contents = context
            .keys()
            .into_iter()
            .filter(|&key| Self::owner(context, key).as_deref() == Some(loaded.name.as_str()))
            .map(|key| context.bind(key))
            .collect();
        self.brightness = vec![Color::WHITE; self.contents.len()];
        self.scroll = SettingsScroll::default();
        self.tooltips = ContentTooltips::default();
        self.frame.pressed = None;
        self.shown = true;
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        // ModsDialog's ResizeEvent hides currentContent rather than rebuilding it.
        self.shown = false;
        self.frame.pressed = None;
    }

    pub fn resume_pointer(&mut self, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
    }
    pub fn tooltip_targets(&self) -> &[TooltipTarget] {
        &self.tooltips.targets
    }

    fn cols(&self) -> usize {
        (self.frame.width / (110.0 * self.frame.scale)).min(14.0) as usize
    }

    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(0.0, 82.0 * s, self.frame.width, self.frame.height - 146.0 * s)
    }

    fn content_height(&self) -> f32 {
        self.contents.len().div_ceil(self.cols()) as f32 * 50.0 * self.frame.scale
    }

    fn content_bounds(&self, index: usize) -> Bounds {
        let pane = self.pane();
        let size = 50.0 * self.frame.scale;
        let height = self.content_height();
        let available = SettingsScroll::content_width(pane, height, self.frame.scale);
        let width = self.contents.len().min(self.cols()) as f32 * size;
        let top = pane.y + pane.height - (pane.height - height).max(0.0) / 2.0
            + self.scroll.offset(pane, height);
        Bounds::new(
            pane.x + (available - width) / 2.0 + (index % self.cols()) as f32 * size,
            top - (index / self.cols() + 1) as f32 * size,
            size,
            size,
        )
    }

    fn hit(&self) -> Option<usize> {
        let [x, y] = self.frame.pointer;
        if self.frame.close_button().contains(x, y) {
            return Some(0);
        }
        if self.pane().contains(x, y) {
            for index in 0..self.contents.len() {
                if self.content_bounds(index).contains(x, y) {
                    return Some(index + 1);
                }
            }
        }
        None
    }

    pub fn hand_cursor(&self) -> bool {
        self.shown && self.hit().is_some()
    }

    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
        let pane = self.pane();
        let content = self.content_height();
        match event {
            UiInput::PointerMoved { x, y } => {
                if self.scroll.drag(self.frame.pointer, [x, y], pane, content, self.frame.scale) {
                    self.frame.pressed = None;
                }
                self.frame.pointer = [x, y];
            }
            UiInput::PointerDown => {
                self.frame.pressed = if self.scroll.press(self.frame.pointer, pane, content, self.frame.scale) {
                    None
                } else {
                    self.hit()
                };
            }
            UiInput::PointerUp => {
                self.scroll.release();
                let pressed = self.frame.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(0) => self.shown = false,
                        Some(id) => {
                            self.frame.pointer = [-1.0, -1.0];
                            return vec![UiAction::ShowContentInfo(self.contents[id - 1].clone())];
                        }
                        None => {}
                    }
                }
            }
            UiInput::Scroll { amount } => self.scroll.wheel(amount, pane, content),
            UiInput::KeyEscape => {
                self.shown = false;
                self.frame.pressed = None;
            }
            _ => {}
        }
        Vec::new()
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        context: &DatabaseContext<'_>,
        bundle: &Bundle,
        styles: &Styles,
        _metrics: &impl TextMetrics,
        delta_ticks: f32,
    ) {
        self.frame.background(list, bundle, styles, &self.title);
        self.frame.text_button(
            list,
            bundle,
            styles,
            0,
            self.frame.close_button(),
            "@back",
            Some("left"),
            true,
        );
        let s = self.frame.scale;
        let hovered = self.hit();
        self.tooltips.targets.clear();
        let pane = self.pane();
        list.push_clip(pane.rect());
        for (index, value) in self.contents.iter().enumerate() {
            let bounds = self.content_bounds(index);
            let over = hovered == Some(index + 1);
            let state = if self.frame.pressed == Some(index + 1) {
                "down"
            } else if over {
                "over"
            } else {
                "up"
            };
            styles
                .get("flati")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            let brightness = &mut self.brightness[index];
            brightness.lerp(
                if over {
                    Color::WHITE
                } else {
                    Color::LIGHT_GRAY
                },
                0.4 * delta_ticks,
            );
            list.color = *brightness;
            let content = context.content_value(value);
            let icon = content.ui_icon.as_ref().unwrap();
            // Vars.iconMed is 8 * 4; Image uses aspect-preserving fit in this cell.
            let fit = (32.0 * s / icon.width).min(32.0 * s / icon.height);
            list.sprite(
                &icon.name,
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
            self.tooltips.add(pane, index, bounds, &content.localized_name, false);
        }
        list.pop_clip();
        self.scroll.draw(list, styles, pane, self.content_height(), s);
        list.reset();
    }
}
