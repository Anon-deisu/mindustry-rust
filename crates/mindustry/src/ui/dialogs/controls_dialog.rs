// Source: core/src/mindustry/ui/dialogs/KeybindDialog.java
//! Searchable keybind table and the original two-stage axis-rebind dialog.
//! Commands mutate the canonical KeyBindings owner, which persists Arc keybind settings and then
//! acknowledges the operation. Keyboard, mouse, and wheel capture use the backend's actual Key.

use super::network_widgets::DialogFrame;
use crate::{
    arc::scene::ui::text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldStyle},
    graphics::draw::{DrawList, FontKind, align},
    input::binding::{Binding, BindingValue, Key, KeyBindings, KeyType},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
    },
};
use std::io;

const MODAL_CANCEL: usize = usize::MAX - 1;
const MODAL_ACCEPT: usize = usize::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsCommand {
    SaveBinding(Binding),
    SetBinding {
        binding: Binding,
        value: BindingValue,
    },
    ResetBinding(Binding),
    ResetBindings,
}

#[derive(Clone, Copy, Debug)]
struct Capture {
    binding: Binding,
    axis: bool,
    min: Option<Key>,
}

#[derive(Clone, Copy)]
enum Row {
    Category(&'static str),
    Binding(Binding),
    Reset,
}

impl Row {
    fn height(self) -> f32 {
        match self {
            Self::Category(_) => 54.0,
            Self::Binding(_) => 44.0,
            Self::Reset => 58.0,
        }
    }
}

pub struct ControlsDialog {
    pub shown: bool,
    pub android: bool,
    pub search: String,
    pub pending: Option<ControlsCommand>,
    pub error: Option<String>,
    frame: DialogFrame,
    scroll: f32,
    search_field: TextField,
    capture: Option<Capture>,
    restore_search_focus: bool,
    scrollbar_drag: Option<f32>,
}

impl Default for ControlsDialog {
    fn default() -> Self {
        Self {
            shown: false,
            android: false,
            search: String::new(),
            pending: None,
            error: None,
            frame: DialogFrame::default(),
            scroll: 0.0,
            search_field: TextField::default(),
            capture: None,
            restore_search_focus: false,
            scrollbar_drag: None,
        }
    }
}

impl ControlsDialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn show(&mut self, metrics: &impl TextMetrics) {
        self.shown = true;
        self.search.clear();
        // KeybindDialog owns one field for its lifetime; shown only clears its text.
        self.search_field.input(&UiInput::TextField(TextFieldInput::ImeCancel), metrics);
        self.search_field.set_focused(false);
        self.search_field.set_text("", metrics);
        self.search_field.set_focused(true);
        self.scroll = 0.0;
        self.scrollbar_drag = None;
        self.capture = None;
        self.restore_search_focus = false;
        self.error = None;
        self.frame.pressed = None;
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }

    // Opening the dialog or returning from an overlay need not move the cursor.
    pub fn sync_pointer(&mut self, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
    }

    /// While true, native input forwards actual key codes rather than text/navigation shortcuts.
    pub fn is_capturing(&self) -> bool {
        self.shown && self.capture.is_some() && self.error.is_none()
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.search_field.cancel_native_repeat(field_id);
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        (self.shown
            && self.capture.is_none()
            && self.pending.is_none()
            && self.error.is_none()
            && self.search_field.focused())
        .then(|| self.search_field.instance_id())
    }

    pub fn operation_completed(&mut self, command: &ControlsCommand) {
        self.pending = None;
        if matches!(command, ControlsCommand::SetBinding { .. }) {
            self.finish_capture();
        }
    }

    // Dialog.hide restores the keyboard focus saved by Dialog.show.
    fn finish_capture(&mut self) {
        self.capture = None;
        self.search_field.set_focused(self.restore_search_focus);
        self.restore_search_focus = false;
    }

    pub fn operation_failed(&mut self, message: String) {
        self.pending = None;
        self.error = Some(message);
    }

    fn dispatch(&mut self, command: ControlsCommand) -> Vec<ControlsCommand> {
        self.pending = Some(command);
        vec![command]
    }

    fn name<'a>(binding: Binding, bundle: &'a Bundle) -> &'a str {
        bundle
            .get(&format!("keybind.{}.name", binding.name()))
            .unwrap_or(binding.name())
    }

    fn rows(&self, bundle: &Bundle) -> Vec<Row> {
        let mut rows = Vec::new();
        let search = self.search.to_lowercase();
        let mut category = None;
        for binding in Binding::ALL {
            if !search.is_empty() && !Self::name(binding, bundle).to_lowercase().contains(&search) {
                continue;
            }
            if let Some(next) = binding.category() {
                if category != Some(next) {
                    rows.push(Row::Category(next));
                    category = Some(next);
                }
            }
            rows.push(Row::Binding(binding));
        }
        rows.push(Row::Reset);
        rows
    }

    fn pane(&self) -> Bounds {
        let f = &self.frame;
        let width = (1000.0 * f.scale).min(f.width - 40.0 * f.scale);
        Bounds::new(
            (f.width - width) / 2.0,
            82.0 * f.scale,
            width,
            f.height - 200.0 * f.scale,
        )
    }

    fn search_bounds(&self) -> Bounds {
        let p = self.pane();
        Bounds::new(
            p.x + 36.0 * self.frame.scale,
            p.y + p.height + 4.0 * self.frame.scale,
            p.width - 36.0 * self.frame.scale,
            44.0 * self.frame.scale,
        )
    }

    fn row_bounds(&self, index: usize, rows: &[Row]) -> Bounds {
        let p = self.pane();
        let height = rows[index].height() * self.frame.scale;
        let offset = 10.0 + rows[..index].iter().map(|row| row.height()).sum::<f32>();
        Bounds::new(
            p.x,
            p.y + p.height + self.scroll - offset * self.frame.scale - height,
            p.width - 20.0 * self.frame.scale,
            height,
        )
    }

    fn binding_button(&self, row: Bounds, reset: bool) -> Bounds {
        let width = (140.0 * self.frame.scale).min(row.width * 0.21);
        Bounds::new(
            row.x + row.width
                - width * if reset { 1.0 } else { 2.0 }
                - if reset { 0.0 } else { 4.0 * self.frame.scale },
            row.y + 2.0 * self.frame.scale,
            width,
            40.0 * self.frame.scale,
        )
    }

    fn reset_button(&self, row: Bounds) -> Bounds {
        Bounds::new(row.x, row.y, row.width, 50.0 * self.frame.scale)
    }

    fn content_height(&self, rows: &[Row]) -> f32 {
        (10.0 + rows.iter().map(|row| row.height()).sum::<f32>()) * self.frame.scale
    }

    fn max_scroll(&self, rows: &[Row]) -> f32 {
        (self.content_height(rows) - self.pane().height).max(0.0)
    }

    fn scroll_track(&self) -> Bounds {
        let p = self.pane();
        Bounds::new(
            p.x + p.width - 10.0 * self.frame.scale,
            p.y,
            10.0 * self.frame.scale,
            p.height,
        )
    }

    fn scroll_thumb(&self, rows: &[Row]) -> Bounds {
        let p = self.scroll_track();
        let height = (p.height * p.height / self.content_height(rows))
            .min(p.height)
            .max(20.0 * self.frame.scale);
        let fraction = if self.max_scroll(rows) == 0.0 {
            0.0
        } else {
            self.scroll / self.max_scroll(rows)
        };
        Bounds::new(
            p.x,
            p.y + (p.height - height) * (1.0 - fraction),
            p.width,
            height,
        )
    }

    fn modal(&self) -> Bounds {
        self.frame.center(500.0, 240.0)
    }

    fn modal_button(&self, index: usize, count: usize) -> Bounds {
        let p = self.modal();
        let width =
            (210.0 * self.frame.scale).min((p.width - 20.0 * self.frame.scale) / count as f32);
        Bounds::new(
            p.x + (p.width - width * count as f32) / 2.0 + index as f32 * width,
            p.y + 8.0 * self.frame.scale,
            width - 4.0 * self.frame.scale,
            64.0 * self.frame.scale,
        )
    }

    fn capture_button(&self) -> Option<usize> {
        self.frame.hits([
            (MODAL_CANCEL, self.modal_button(0, 2), true),
            (MODAL_ACCEPT, self.modal_button(1, 2), true),
        ])
    }

    fn hit(&self, rows: &[Row], bindings: &KeyBindings) -> Option<usize> {
        if self.pending.is_some() {
            return None;
        }
        if self.error.is_some() {
            return self
                .frame
                .hits([(MODAL_ACCEPT, self.modal_button(0, 1), true)]);
        }
        if self.capture.is_some() {
            return self.capture_button();
        }
        if let Some(id) = self.frame.hits([
            (0, self.frame.footer(0, 1), true),
            (1, self.search_bounds(), true),
            (2, self.scroll_track(), self.max_scroll(rows) > 0.0),
        ]) {
            return Some(id);
        }
        if !self
            .pane()
            .contains(self.frame.pointer[0], self.frame.pointer[1])
        {
            return None;
        }
        for (index, row) in rows.iter().enumerate() {
            let b = self.row_bounds(index, rows);
            match row {
                Row::Category(_) => {}
                Row::Binding(binding) => {
                    if let Some(id) = self.frame.hits([
                        (10 + index * 2, self.binding_button(b, false), true),
                        (
                            11 + index * 2,
                            self.binding_button(b, true),
                            *binding != Binding::Menu && !bindings.is_default(*binding),
                        ),
                    ]) {
                        return Some(id);
                    }
                }
                Row::Reset => {
                    if self
                        .reset_button(b)
                        .contains(self.frame.pointer[0], self.frame.pointer[1])
                    {
                        return Some(3);
                    }
                }
            }
        }
        None
    }

    pub fn capture_key(&mut self, key: Key) -> Vec<ControlsCommand> {
        if self.pending.is_some() || self.error.is_some() {
            return Vec::new();
        }
        let Some(mut capture) = self.capture else {
            return Vec::new();
        };
        // Back and Unbind cancel every mouse touchDown before it reaches
        // the binding listener. The normal click path activates the buttons.
        if key.key_type() == KeyType::Mouse && (self.android || self.capture_button().is_some()) {
            return Vec::new();
        }
        if key == Key::Scroll && !capture.axis {
            return Vec::new();
        }
        // Each axis step opens a new dialog. A held Back/Unbind belongs to the old one.
        self.frame.pressed = None;
        let value = if capture.axis && !key.is_axis() {
            if let Some(min) = capture.min {
                BindingValue::Axis(min, key)
            } else {
                capture.min = Some(key);
                self.capture = Some(capture);
                // KeybindDialog saves the current value before prompting for max.
                // The first key stays local until the pair is complete.
                return self.dispatch(ControlsCommand::SaveBinding(capture.binding));
            }
        } else {
            BindingValue::Key(key)
        };
        self.dispatch(ControlsCommand::SetBinding {
            binding: capture.binding,
            value,
        })
    }

    fn activate(
        &mut self, id: usize, rows: &[Row], metrics: &impl TextMetrics,
    ) -> Vec<ControlsCommand> {
        match id {
            0 => {
                self.search_field.input(&UiInput::TextField(TextFieldInput::ImeCancel), metrics);
                self.shown = false;
                self.search_field.set_focused(false);
            }
            1 => self.search_field.set_focused(true),
            2 => {}
            3 => return self.dispatch(ControlsCommand::ResetBindings),
            MODAL_CANCEL => self.finish_capture(),
            MODAL_ACCEPT if self.error.is_some() => self.error = None,
            MODAL_ACCEPT => {
                return self.dispatch(ControlsCommand::SetBinding {
                    binding: self.capture.unwrap().binding,
                    value: BindingValue::Key(Key::Unset),
                });
            }
            _ => {
                let Row::Binding(binding) = rows[(id - 10) / 2] else {
                    unreachable!()
                };
                if (id - 10) % 2 == 1 {
                    return self.dispatch(ControlsCommand::ResetBinding(binding));
                }
                self.restore_search_focus = self.search_field.focused();
                self.search_field.input(&UiInput::TextField(TextFieldInput::ImeCancel), metrics);
                self.search_field.set_focused(false);
                self.capture = Some(Capture {
                    binding,
                    axis: binding.is_axis(),
                    min: None,
                });
            }
        }
        Vec::new()
    }

    pub fn input(
        &mut self,
        input: UiInput,
        bindings: &KeyBindings,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<UiAction>> {
        let mut actions = Vec::new();
        if self.capture.is_none() && self.pending.is_none() && self.error.is_none() {
            let bounds = self.search_bounds();
            self.search_field.scale = self.frame.scale;
            self.search_field.mobile = self.android;
            self.search_field.set_bounds(bounds, metrics);
            if input == UiInput::PointerDown {
                let [x, y] = self.frame.pointer;
                self.search_field.input(&UiInput::PointerMoved { x, y }, metrics);
            }
            let response = self.search_field.input(&input, metrics);
            for command in response.commands {
                match command {
                    // KeybindDialog installs a change listener, not a typed listener.
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { .. } => {
                        // Arc TextField.next leaves focus unchanged when no next field exists.
                        actions.push(UiAction::TextFieldCommand(
                            TextFieldCommand::OnscreenKeyboard(false),
                        ));
                    }
                    command => actions.push(UiAction::TextFieldCommand(command)),
                }
            }
            if response.changed {
                self.search = self.search_field.text()
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                self.scroll = 0.0;
                // rebuildBinds clears the old buttons, even when a new row reuses an ID.
                if matches!(self.frame.pressed, Some(2..)) {
                    self.frame.pressed = None;
                }
                self.scrollbar_drag = None;
            }
        }
        actions.extend(
            self.input_bindings(input, bindings, bundle, metrics)
                .into_iter()
                .map(UiAction::ControlsCommand),
        );
        Ok(actions)
    }

    fn input_bindings(
        &mut self,
        input: UiInput,
        bindings: &KeyBindings,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Vec<ControlsCommand> {
        let rows = self.rows(bundle);
        match input {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if let Some(offset) = self.scrollbar_drag {
                    let track = self.scroll_track();
                    let thumb = self.scroll_thumb(&rows);
                    self.scroll = ((track.y + track.height - thumb.height - (y - offset))
                        / (track.height - thumb.height)
                        * self.max_scroll(&rows))
                    .clamp(0.0, self.max_scroll(&rows));
                }
            }
            UiInput::KeyBindingEvent(key) => return self.capture_key(key),
            UiInput::KeyEscape if self.pending.is_none() => {
                if self.error.take().is_none() {
                    if self.capture.is_some() {
                        return self.capture_key(Key::Escape);
                    }
                    self.search_field.input(&UiInput::TextField(TextFieldInput::ImeCancel), metrics);
                    self.shown = false;
                    self.search_field.set_focused(false);
                }
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.hit(&rows, bindings);
                if self.frame.pressed == Some(2) {
                    let thumb = self.scroll_thumb(&rows);
                    if thumb.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                        self.scrollbar_drag = Some(self.frame.pointer[1] - thumb.y);
                    } else {
                        let direction = if self.frame.pointer[1] > thumb.y {
                            -1.0
                        } else {
                            1.0
                        };
                        self.scroll = (self.scroll + direction * self.pane().height)
                            .clamp(0.0, self.max_scroll(&rows));
                    }
                } else if self.capture.is_some() && self.frame.pressed.is_none() {
                    return self.capture_key(Key::MouseLeft);
                }
            }
            UiInput::PointerUp => {
                self.scrollbar_drag = None;
                let pressed = self.frame.pressed.take();
                if let Some(id) = self.hit(&rows, bindings).filter(|id| Some(*id) == pressed) {
                    return self.activate(id, &rows, metrics);
                }
            }
            UiInput::PointerRightDown if self.capture.is_some() => {
                return self.capture_key(Key::MouseRight);
            }
            UiInput::PointerMiddleDown if self.capture.is_some() => {
                return self.capture_key(Key::MouseMiddle);
            }
            UiInput::Scroll { amount } if self.pending.is_none() && self.error.is_none() => {
                if self.capture.is_some() {
                    return self.capture_key(Key::Scroll);
                }
                self.scroll = (self.scroll + amount * 40.0 * self.frame.scale)
                    .clamp(0.0, self.max_scroll(&rows));
            }
            UiInput::KeyEnter if self.error.is_some() => self.error = None,
            _ => {}
        }
        Vec::new()
    }

    fn button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        id: usize,
        b: Bounds,
        label: &str,
        enabled: bool,
    ) {
        let enabled = enabled && self.pending.is_none();
        let state = if !enabled {
            "disabled"
        } else if self.frame.pressed == Some(id) {
            "down"
        } else if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("grayt")
            .drawable(state)
            .unwrap()
            .draw(list, b, self.frame.scale, 1.0);
        list.color = if enabled { WHITE } else { rgba(0x808080ff) };
        list.text(
            bundle.resolve(label),
            [b.x + b.width / 2.0, b.y + b.height / 2.0],
            self.frame.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        bindings: &KeyBindings,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let f = &self.frame;
        f.background(list, bundle, styles, "@keybind.title");
        let search = self.search_bounds();
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            icon_code("zoom").unwrap(),
            [search.x - 20.0 * f.scale, search.y + search.height / 2.0],
        );
        self.search_field.scale = f.scale;
        self.search_field.mobile = self.android;
        self.search_field.style =
            TextFieldStyle::from_style(styles.get("defaultField"), assets, f.scale);
        self.search_field.set_bounds(search, metrics);
        self.search_field.draw(list, metrics, 1.0);
        let rows = self.rows(bundle);
        list.push_clip(self.pane().rect());
        for (index, row) in rows.iter().enumerate() {
            let b = self.row_bounds(index, &rows);
            match row {
                Row::Category(category) => {
                    list.color = rgba(0x7f7f7fff);
                    let key = format!("category.{category}.name");
                    list.text(
                        bundle.get(&key).unwrap_or(category),
                        [b.x + b.width / 2.0, b.y + b.height - 20.0 * f.scale],
                        f.scale,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                    list.rect(
                        b.x + 6.0 * f.scale,
                        b.y + 10.0 * f.scale,
                        b.width - 12.0 * f.scale,
                        3.0 * f.scale,
                    );
                }
                Row::Binding(binding) => {
                    let rebind = self.binding_button(b, false);
                    let value_width = (190.0 * f.scale).min(b.width * 0.24);
                    let value_x = rebind.x - value_width - 20.0 * f.scale;
                    list.color = WHITE;
                    list.text_wrapped(
                        Self::name(*binding, bundle),
                        [b.x + 8.0 * f.scale, b.y + b.height / 2.0],
                        value_x - b.x - 24.0 * f.scale,
                        f.scale,
                        align::LEFT,
                        FontKind::Default,
                    );
                    let value = bindings.get(*binding);
                    list.color = if !binding.is_axis() && value == BindingValue::Key(Key::Unset) {
                        rgba(0x3f3f3fff)
                    } else {
                        rgba(0xffd37fff)
                    };
                    let label = match value {
                        BindingValue::Key(key) => key.display_name().to_owned(),
                        BindingValue::Axis(min, max) => {
                            format!("{} [red]/[] {}", min.display_name(), max.display_name())
                        }
                    };
                    list.text_wrapped(
                        label,
                        [value_x, b.y + b.height / 2.0],
                        value_width,
                        f.scale,
                        align::LEFT,
                        FontKind::Default,
                    );
                    self.button(
                        list,
                        bundle,
                        styles,
                        10 + index * 2,
                        rebind,
                        "@settings.rebind",
                        true,
                    );
                    if *binding != Binding::Menu {
                        self.button(
                            list,
                            bundle,
                            styles,
                            11 + index * 2,
                            self.binding_button(b, true),
                            "@settings.resetKey",
                            !bindings.is_default(*binding),
                        );
                    }
                }
                Row::Reset => self.button(
                    list,
                    bundle,
                    styles,
                    3,
                    self.reset_button(b),
                    "@settings.reset",
                    true,
                ),
            }
        }
        list.pop_clip();
        let track = self.scroll_track();
        list.color = rgba(0x171717ff);
        list.rect(track.x, track.y, track.width, track.height);
        let thumb = self.scroll_thumb(&rows);
        list.color = rgba(0x7f7f7fff);
        list.rect(thumb.x, thumb.y, thumb.width, thumb.height);
        f.button(
            list,
            bundle,
            styles,
            0,
            f.footer(0, 1),
            "@back",
            self.pending.is_none(),
        );
        if self.capture.is_some() || self.error.is_some() {
            styles
                .get("defaultDialog")
                .drawable("stageBackground")
                .unwrap()
                .draw(list, Bounds::new(0.0, 0.0, f.width, f.height), f.scale, 1.0);
            let p = self.modal();
            styles
                .get("defaultDialog")
                .drawable("background")
                .unwrap()
                .draw(list, p, f.scale, 1.0);
            let title = if self.error.is_some() {
                bundle.resolve("@error.title")
            } else {
                Self::name(self.capture.unwrap().binding, bundle)
            };
            list.color = rgba(0xffd37fff);
            list.text(
                title,
                [p.x + p.width / 2.0, p.y + p.height - 28.0 * f.scale],
                f.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            let message = if let Some(error) = &self.error {
                error.as_str()
            } else if self.capture.unwrap().axis {
                "@keybind.press.axis"
            } else {
                "@keybind.press"
            };
            f.label(
                list,
                bundle,
                message,
                Bounds::new(
                    p.x + 40.0 * f.scale,
                    p.y + 88.0 * f.scale,
                    p.width - 80.0 * f.scale,
                    p.height - 144.0 * f.scale,
                ),
            );
            if self.error.is_some() {
                f.button(
                    list,
                    bundle,
                    styles,
                    MODAL_ACCEPT,
                    self.modal_button(0, 1),
                    "@ok",
                    true,
                );
            } else {
                f.button(
                    list,
                    bundle,
                    styles,
                    MODAL_CANCEL,
                    self.modal_button(0, 2),
                    "@back",
                    self.pending.is_none(),
                );
                f.button(
                    list,
                    bundle,
                    styles,
                    MODAL_ACCEPT,
                    self.modal_button(1, 2),
                    "@settings.unbindKey",
                    self.pending.is_none(),
                );
            }
        }
        list.reset();
    }
}
