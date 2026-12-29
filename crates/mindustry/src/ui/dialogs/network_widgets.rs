// Source: core/src/mindustry/ui/dialogs/BaseDialog.java
//! Shared native drawing/layout of the network and mod dialog leaves.
use crate::{
    arc::scene::ui::{
        text_field::{
            TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldInput, TextFieldStyle,
            next_focus,
        },
        tooltip::{Tooltip, TooltipTarget},
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::{icon_code, icon_font},
        menu_builder::MenuAssetSource,
    },
};
use std::{collections::HashMap, io};

/// Each dialog owns its Arc fields, including clipboard identity and IME composition.
pub(super) struct DialogFields<const N: usize> {
    pub fields: [TextField; N],
}

#[derive(Default)]
pub(super) struct FieldChanges {
    pub actions: Vec<UiAction>,
    pub changed: Option<(usize, String)>,
    pub enter: Option<usize>,
}

impl<const N: usize> DialogFields<N> {
    pub fn new(lengths: [usize; N]) -> Self {
        Self {
            fields: lengths.map(|length| {
                let mut field = TextField::default();
                field.max_length = length;
                field
            }),
        }
    }

    pub fn prepare(
        &mut self,
        index: usize,
        text: &str,
        bounds: Bounds,
        scale: f32,
        mobile: bool,
        metrics: &impl TextMetrics,
    ) {
        let field = &mut self.fields[index];
        field.scale = scale;
        field.mobile = mobile;
        if field.composition.is_none() {
            field.set_text(text, metrics);
        }
        field.set_bounds(bounds, metrics);
    }

    pub fn focus_id(&self, active: &[usize]) -> Option<u64> {
        active.iter()
            .map(|&index| &self.fields[index])
            .find(|field| field.focused())
            .map(TextField::instance_id)
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for field in &mut self.fields {
            field.cancel_native_repeat(field_id);
        }
    }

    pub fn input(
        &mut self,
        active: &[usize],
        target: Option<usize>,
        pointer: [f32; 2],
        event: &UiInput,
        metrics: &impl TextMetrics,
    ) -> io::Result<FieldChanges> {
        if matches!(event, UiInput::PointerDown) {
            for (id, field) in self.fields.iter_mut().enumerate() {
                if Some(id) != target {
                    field.text_input(&TextFieldInput::ImeCancel, metrics);
                    field.set_focused(false);
                } else {
                    field.input(&UiInput::PointerMoved { x: pointer[0], y: pointer[1] }, metrics);
                    field.set_focused(true);
                }
            }
        }
        let mut output = FieldChanges::default();
        let Some(index) = active.iter().copied().find(|&i| self.fields[i].focused()) else {
            return Ok(output);
        };
        let field = &mut self.fields[index];
        let response = field.input(event, metrics);
        if response.changed {
            let text = field.text().map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            output.changed = Some((index, text));
        }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(10 | 13) => output.enter = Some(index),
                TextFieldCommand::Typed(_) => {}
                TextFieldCommand::TraverseFocus { backwards } => {
                    let fields: Vec<_> = active.iter().map(|&id| {
                        let field = &self.fields[id];
                        TextFieldFocusTarget {
                            id,
                            position: [field.bounds.x, field.bounds.y],
                            visible: true,
                            disabled: field.disabled,
                            focus_traversal: field.focus_traversal,
                        }
                    }).collect();
                    let b = self.fields[index].bounds;
                    if let Some(next) = next_focus(index, [b.x, b.y], &fields, backwards) {
                        self.fields[index].set_focused(false);
                        self.fields[next].set_focused(true);
                    } else {
                        output.actions.push(UiAction::TextFieldCommand(
                            TextFieldCommand::OnscreenKeyboard(false),
                        ));
                    }
                }
                command => output.actions.push(UiAction::TextFieldCommand(command)),
            }
        }
        Ok(output)
    }

    pub fn draw(
        &mut self,
        index: usize,
        list: &mut DrawList,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let field = &mut self.fields[index];
        field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, field.scale);
        field.prepare(metrics);
        field.draw(list, metrics, 1.0);
    }
}

#[derive(Default)]
pub(super) struct DialogTooltips(HashMap<usize, Tooltip>);

impl DialogTooltips {
    // Source: core/src/mindustry/core/UI.java (addDescTooltip)
    pub fn description(&mut self, id: usize, actor: Bounds, text: &str) -> TooltipTarget {
        let tooltip = self.0.entry(id).or_insert_with(|| {
            let tooltip = Tooltip::label(
                format!("[lightgray]{text}"),
                FontKind::Default,
                Some(crate::ui::styles::Drawable::Tinted("whiteui", rgba(0x000000cc))),
                4.0,
            );
            tooltip.set_allow_mobile(true);
            tooltip
        });
        tooltip.set_below_actor(actor);
        TooltipTarget { bounds: actor, tooltip: tooltip.clone() }
    }
    pub fn target(&mut self, id: usize, bounds: Bounds, text: &str) -> TooltipTarget {
        let tooltip = self.0.entry(id).or_insert_with(|| Tooltip::new(text));
        if tooltip.text() != text {
            *tooltip = Tooltip::new(text);
        }
        TooltipTarget { bounds, tooltip: tooltip.clone() }
    }
}

/// Retain the listeners across frames while publishing only the portion of
/// each laid-out actor inside its ScrollPane's clipping rectangle.
#[derive(Default)]
pub(crate) struct ContentTooltips {
    listeners: HashMap<usize, Tooltip>,
    pub targets: Vec<TooltipTarget>,
}

impl ContentTooltips {
    pub fn add(
        &mut self,
        pane: Bounds,
        id: usize,
        actor: Bounds,
        text: &str,
        button_background: bool,
    ) {
        let x = actor.x.max(pane.x);
        let y = actor.y.max(pane.y);
        let right = (actor.x + actor.width).min(pane.x + pane.width);
        let top = (actor.y + actor.height).min(pane.y + pane.height);
        if right <= x || top <= y {
            return;
        }
        let listener = self.listeners.entry(id).or_insert_with(|| {
            if button_background {
                Tooltip::label(
                    text,
                    FontKind::Default,
                    Some(crate::ui::styles::Drawable::Atlas("button")),
                    12.0,
                )
            } else {
                Tooltip::new(text)
            }
        });
        if listener.text() != text {
            listener.set_text(text);
        }
        self.targets.push(TooltipTarget {
            tooltip: listener.clone(),
            bounds: Bounds::new(x, y, right - x, top - y),
        });
    }
}

pub(crate) struct DialogFrame {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub pointer: [f32; 2],
    pub pressed: Option<usize>,
}
impl Default for DialogFrame {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
        }
    }
}
impl DialogFrame {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    pub fn center(&self, width: f32, height: f32) -> Bounds {
        let w = (width * self.scale).min(self.width - 24.0 * self.scale);
        let h = (height * self.scale).min(self.height - 100.0 * self.scale);
        Bounds::new((self.width - w) / 2.0, (self.height - h) / 2.0, w, h)
    }
    pub fn footer(&self, index: usize, count: usize) -> Bounds {
        let w = (210.0 * self.scale).min((self.width - 24.0 * self.scale) / count as f32);
        Bounds::new(
            (self.width - w * count as f32) / 2.0 + index as f32 * w,
            8.0 * self.scale,
            w - 8.0 * self.scale,
            64.0 * self.scale,
        )
    }
    pub fn background(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, title: &str) {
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
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve(title),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 40.0 * self.scale,
            3.0 * self.scale,
        );
    }
    pub fn button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        id: usize,
        bounds: Bounds,
        text: &str,
        enabled: bool,
    ) {
        self.text_button(list, bundle, styles, id, bounds, text, None, enabled);
    }
    pub fn close_button(&self) -> Bounds {
        let width = (210.0 * self.scale).min(self.width - 24.0 * self.scale);
        Bounds::new((self.width - width) / 2.0, 8.0 * self.scale, width, 64.0 * self.scale)
    }
    pub fn text_button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        id: usize,
        bounds: Bounds,
        text: &str,
        icon: Option<&str>,
        enabled: bool,
    ) {
        if enabled {
            list.cursor_hit(bounds.rect(), crate::ui::fonts::Cursor::Hand);
        }
        let state = if !enabled {
            "disabled"
        } else if self.pressed == Some(id) {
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
        list.color = if enabled { WHITE } else { rgba(0x808080ff) };
        let image_width = if let Some(icon) = icon {
            crate::ui::icon_draw::centered_font(
                list,
                icon_code(icon).unwrap(),
                icon_font(icon),
                [bounds.x + 28.0 * self.scale, bounds.y + bounds.height / 2.0],
            );
            32.0 * self.scale
        } else {
            0.0
        };
        list.text(
            bundle.resolve(text),
            [
                bounds.x + (bounds.width + image_width) / 2.0,
                bounds.y + bounds.height / 2.0,
            ],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    pub fn field(
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        text: &str,
        focused: bool,
        valid: bool,
    ) {
        list.cursor_hit(bounds.rect(), crate::ui::fonts::Cursor::Ibeam);
        list.color = rgba(0x00000099);
        list.rect(bounds.x, bounds.y, bounds.width, bounds.height);
        list.color = if !valid {
            rgba(0xf25555ff)
        } else if focused {
            rgba(0xffd37fff)
        } else {
            rgba(0x707070ff)
        };
        list.rect(bounds.x, bounds.y, bounds.width, 2.0 * self.scale);
        list.push_clip(bounds.rect());
        list.color = WHITE;
        list.text(
            text,
            [bounds.x + 8.0 * self.scale, bounds.y + bounds.height / 2.0],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        list.pop_clip();
    }
    pub fn player_color(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        id: usize,
        bounds: Bounds,
        color: crate::arc::graphics::Color,
    ) {
        let state = if self.pressed == Some(id) {
            "down"
        } else if bounds.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("squarei")
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        let side = 40.0 * self.scale;
        list.color = color;
        list.rect(
            bounds.x + (bounds.width - side) / 2.0,
            bounds.y + (bounds.height - side) / 2.0,
            side,
            side,
        );
    }
    pub fn icon_button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        id: usize,
        bounds: Bounds,
        icon: &str,
        style: &str,
        enabled: bool,
        checked: bool,
    ) {
        if enabled {
            list.cursor_hit(bounds.rect(), crate::ui::fonts::Cursor::Hand);
        }
        let over = bounds.contains(self.pointer[0], self.pointer[1]);
        let state = if !enabled {
            "disabled"
        } else if self.pressed == Some(id) {
            "down"
        } else if over {
            "over"
        } else {
            "up"
        };
        // emptyi intentionally has no background drawables.
        if let Some(background) = styles.get(style).drawable(state) {
            background.draw(list, bounds, self.scale, 1.0);
        }
        list.color = if !enabled {
            rgba(0x808080ff)
        } else if style == "grayi" {
            if self.pressed == Some(id) {
                WHITE
            } else {
                rgba(0xbfbfbfff)
            }
        } else if checked || self.pressed == Some(id) {
            rgba(0xffd37fff)
        } else if over {
            rgba(0xbfbfbfff)
        } else {
            WHITE
        };
        crate::ui::icon_draw::centered_font(
            list,
            icon_code(icon).unwrap(),
            icon_font(icon),
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            ],
        );
    }
    pub fn checkbox(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        bounds: Bounds,
        label: &str,
        checked: bool,
        enabled: bool,
    ) {
        let over = bounds.contains(self.pointer[0], self.pointer[1]);
        let image = match (checked, enabled, over) {
            (true, false, _) => "checkboxOnDisabled",
            (false, false, _) => "checkboxOffDisabled",
            (true, true, true) => "checkboxOnOver",
            (false, true, true) => "checkboxOver",
            (true, true, false) => "checkboxOn",
            (false, true, false) => "checkboxOff",
        };
        styles.get("defaultCheck").drawable(image).unwrap().draw(
            list,
            Bounds::new(
                bounds.x,
                bounds.y + (bounds.height - 32.0 * self.scale) / 2.0,
                32.0 * self.scale,
                32.0 * self.scale,
            ),
            self.scale,
            1.0,
        );
        list.color = if enabled { WHITE } else { rgba(0x808080ff) };
        list.text(
            bundle.resolve(label),
            [bounds.x + 38.0 * self.scale, bounds.y + bounds.height / 2.0],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
    }
    pub fn label(&self, list: &mut DrawList, bundle: &Bundle, text: &str, bounds: Bounds) {
        list.color = WHITE;
        list.text_wrapped(
            bundle.resolve(text),
            [bounds.x, bounds.y + bounds.height],
            bounds.width,
            self.scale,
            align::TOP | align::LEFT,
            FontKind::Default,
        );
    }
    pub fn message(&self, list: &mut DrawList, text: &str, bounds: Bounds) {
        list.color = WHITE;
        list.text_wrapped(
            text,
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            ],
            bounds.width,
            self.scale,
            align::CENTER,
            FontKind::Default,
        );
    }
    pub fn hits(&self, buttons: impl IntoIterator<Item = (usize, Bounds, bool)>) -> Option<usize> {
        buttons
            .into_iter()
            .find(|(_, b, enabled)| *enabled && b.contains(self.pointer[0], self.pointer[1]))
            .map(|(id, _, _)| id)
    }
}

pub(crate) fn append_text(value: &mut String, text: &str, max_length: usize) {
    let mut length = value.encode_utf16().count();
    for ch in text.chars().filter(|ch| !ch.is_control()) {
        if length + ch.len_utf16() > max_length {
            break;
        }
        length += ch.len_utf16();
        value.push(ch);
    }
}
