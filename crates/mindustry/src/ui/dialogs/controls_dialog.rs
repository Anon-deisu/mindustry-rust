// Source: core/src/mindustry/ui/dialogs/KeybindDialog.java
//! The binding table uses KeyBind.all's live order, including script bindings.
//! Rebinding and resetting write only the selected entries to Core.settings.

use super::{
    base_dialog::{BaseDialogLayout, DialogFade, draw_dialog_button},
    network_widgets::DialogFrame,
};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::{
            scroll_pane::ScrollPane,
            text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldStyle},
        },
        util::strings::capitalize,
    },
    graphics::{Pal, draw::{DrawList, FontKind, align}},
    input::binding::{Binding, BindingValue, Key, KeyBind, KeyBindings},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, ellipsis},
        fonts::{Cursor, icon_code},
        menu_builder::MenuAssetSource,
    },
};

const MODAL_CANCEL: usize = usize::MAX - 1;
const MODAL_ACCEPT: usize = usize::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsCommand {
    SetBinding { binding: usize, value: BindingValue },
    SaveBinding(usize),
    ResetBinding(usize),
    ResetBindings,
}

fn binding_name(binding: &KeyBind, bundle: &Bundle) -> String {
    bundle.get(&format!("keybind.{}.name", binding.name))
        .map_or_else(|| capitalize(&binding.name), str::to_owned)
}

struct Capture {
    binding: usize,
    axis: bool,
    min: Option<Key>,
    fade: DialogFade,
    panel: Bounds,
    title: Bounds,
    message: [f32; 2],
    buttons: [Bounds; 2],
}

impl Capture {
    fn new(binding: usize, axis: bool, min: Option<Key>) -> Self {
        Self {
            binding,
            axis,
            min,
            fade: DialogFade::Queued,
            panel: Bounds::default(),
            title: Bounds::default(),
            message: [0.0; 2],
            buttons: [Bounds::default(); 2],
        }
    }

    fn prompt<'a>(&self, bundle: &'a Bundle) -> &'a str {
        bundle.resolve(if self.axis { "@keybind.press.axis" } else { "@keybind.press" })
    }

    fn layout(
        &mut self,
        scene: Bounds,
        padding: [f32; 4],
        s: f32,
        bindings: &[KeyBind],
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) {
        let [left, right, top, bottom] = padding;
        let title = binding_name(&bindings[self.binding], bundle);
        let message = self.prompt(bundle);
        let font = FontKind::Default;
        let measure = |text: &str| metrics.wrapped_height(text, font, s, f32::INFINITY);
        let title_h = measure(&title);
        let message_h = measure(message);
        // Dialog pads cont and buttons by 3, each button by 3, and the title by 4.
        let w = (metrics.width(&title, font, s) + 8.0 * s)
            .max(metrics.width(message, font, s) + 86.0 * s)
            .max(438.0 * s);
        let h = title_h + message_h + (8.0 + 86.0 + 76.0) * s;
        let x = scene.x + ((scene.width - w - left - right) / 2.0).round();
        let y = scene.y + ((scene.height - h - top - bottom) / 2.0).round();
        self.panel = Bounds::new(x, y, w + left + right, h + top + bottom);
        let center = x + left + w / 2.0;
        self.title = Bounds::new(
            x + left + 4.0 * s,
            y + bottom + h - title_h - 4.0 * s,
            w - 8.0 * s,
            title_h,
        );
        self.message = [center, y + bottom + 119.0 * s + message_h / 2.0];
        self.buttons = [-213.0, 3.0].map(|offset| {
            Bounds::new(center + offset * s, y + bottom + 6.0 * s, 210.0 * s, 64.0 * s)
        });
    }

    fn draw(
        &self,
        frame: &DialogFrame,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        bindings: &[KeyBind],
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let start = list.commands.len();
        let s = frame.scale;
        let style = styles.get("defaultDialog");
        let stage = Bounds::new(0.0, 0.0, frame.width, frame.height);
        list.cursor_hit(stage.rect(), Cursor::Arrow);
        style.drawable("stageBackground").unwrap().draw(list, stage, s, 1.0);
        style.drawable("background").unwrap().draw(list, self.panel, s, 1.0);
        let title = self.title;
        let font = style.font("titleFont").unwrap();
        list.color = style.color("titleFontColor").unwrap();
        list.text(
            ellipsis(&binding_name(&bindings[self.binding], bundle), title.width, font, metrics, s),
            [title.x + title.width / 2.0, title.y + title.height / 2.0],
            s,
            0.0,
            align::CENTER,
            font,
        );
        list.color = WHITE;
        list.text(self.prompt(bundle), self.message, s, 0.0, align::CENTER, FontKind::Default);
        for (b, (id, label, icon)) in self.buttons.into_iter().zip([
            (MODAL_CANCEL, "@back", "left"),
            (MODAL_ACCEPT, "@settings.unbindKey", "cancel"),
        ]) {
            draw_dialog_button(frame, list, styles, bundle, metrics, assets, id, b, label, Some(icon));
        }
        self.fade.apply(list, start);
    }
}

enum RowKind {
    Category(String),
    Binding { id: usize, name: String, value: String },
    Reset,
}

struct Row {
    kind: RowKind,
    bounds: Bounds,
}

#[derive(Default)]
pub struct ControlsDialog {
    pub shown: bool,
    pub search: String,
    pub(super) frame: DialogFrame,
    scene: Bounds,
    dialog: BaseDialogLayout,
    fade: DialogFade,
    zoom: [f32; 2],
    search_field: TextField,
    scroll: ScrollPane,
    rows: Vec<Row>,
    value_x: f32,
    value_width: f32,
    rebind_x: f32,
    capture: Option<Capture>,
    closing: Vec<Capture>,
}

impl ControlsDialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn show(&mut self) {
        self.shown = true;
        self.fade = DialogFade::Queued;
        self.search.clear();
        self.search_field = TextField::default();
        self.frame.pressed = None;
    }

    pub fn request_keyboard(&mut self) {
        self.search_field.set_focused(true);
    }

    fn hide(&mut self) {
        self.search_field.set_focused(false);
        self.shown = false;
        self.fade.hide();
    }

    pub(crate) fn visible(&self) -> bool {
        self.fade.visible()
    }

    pub(super) fn act(&mut self, delta: f32) {
        self.fade.act(delta);
        if self.visible() {
            self.scroll.act(delta);
        }
        if let Some(capture) = &mut self.capture {
            capture.fade.act(delta);
        }
        self.closing.retain_mut(|capture| {
            capture.fade.act(delta);
            capture.fade.visible()
        });
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.scroll.cancel();
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        (self.shown && self.capture.is_none() && self.search_field.focused())
            .then(|| self.search_field.instance_id())
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.search_field.cancel_native_repeat(field_id);
    }

    /// While true, native input forwards actual key codes rather than text/navigation shortcuts.
    pub fn is_capturing(&self) -> bool {
        self.shown && self.capture.is_some()
    }

    pub(crate) fn prepare(
        &mut self,
        scene: Bounds,
        bundle: &Bundle,
        styles: &Styles,
        assets: &impl MenuAssetSource,
        mobile: bool,
        metrics: &impl TextMetrics,
        bindings: &KeyBindings,
    ) {
        self.scene = scene;
        let s = self.frame.scale;
        let padding = assets.drawable_padding("window-empty").map(|v| v * s);
        let [left, right, top, bottom] = padding;
        let inner = Bounds::new(
            scene.x + left,
            scene.y + bottom,
            scene.width - left - right,
            scene.height - top - bottom,
        );
        let title = bundle.resolve("@keybind.title");
        let line = metrics.wrapped_height(title, FontKind::Default, s, f32::INFINITY);
        self.dialog = BaseDialogLayout::new(inner, Some(line), s);
        let cont = self.dialog.cont;
        let field = &mut self.search_field;
        field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        field.scale = s;
        field.mobile = mobile;
        field.prepare(metrics);
        let zoom = assets.glyph_min_size(icon_code("zoom").unwrap(), FontKind::Icon);
        let h = field.pref_height().max(zoom);
        let w = cont.width - 6.0 * s;
        let x = cont.x + 3.0 * s;
        let y = cont.y + cont.height - h - 3.0 * s;
        self.zoom = [x + zoom / 2.0, y + h / 2.0];
        field.set_bounds(Bounds::new(x + zoom, y, w - zoom, h), metrics);
        let pane = Bounds::new(x, cont.y + 3.0 * s, w, cont.height - h - 13.0 * s);
        self.scroll.set_style(styles.get("defaultPane"), assets, s);
        let bindings = bindings.all();
        self.layout_rows(pane, bundle, &bindings, metrics, assets);
        for capture in self.closing.iter_mut().chain(&mut self.capture) {
            capture.layout(scene, padding, s, &bindings, bundle, metrics);
        }
    }

    fn layout_rows(
        &mut self,
        pane: Bounds,
        bundle: &Bundle,
        bindings: &[KeyBind],
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        self.rows.clear();
        let s = self.frame.scale;
        let font = FontKind::Default;
        let width = |text: &str| metrics.width(text, font, s);
        let height = |text: &str| metrics.wrapped_height(text, font, s, f32::INFINITY);
        let search = self.search.to_lowercase();
        let mut category = None;
        let mut name_col = 0.0_f32;
        let mut key_col = 0.0_f32;
        let mut rebind_col = 0.0_f32;
        let mut reset_col = 0.0_f32;
        let refresh = assets.glyph_min_size(icon_code("refresh").unwrap(), FontKind::Icon);
        let mut span_width = (200.0 * s)
            .max(width(bundle.resolve("@settings.reset")) + refresh + 20.0 * s);
        let mut table_h = 10.0 * s;
        let mut row = |kind, h| {
            table_h += h;
            self.rows.push(Row { kind, bounds: Bounds::new(0.0, 0.0, 0.0, h) });
        };
        for (id, binding) in bindings.iter().enumerate() {
            let localized = bundle.get(&format!("keybind.{}.name", binding.name));
            if !search.is_empty()
                && !localized.unwrap_or(&binding.name).to_lowercase().contains(&search)
            {
                continue;
            }
            if let Some(next) = binding.category.as_deref()
                && category != Some(next)
            {
                let text = bundle.get(&format!("category.{next}.name"))
                    .map_or_else(|| capitalize(next), str::to_owned);
                span_width = span_width.max(width(&text) + 20.0 * s);
                let h = height(&text) + (10.0 + 4.0 + 3.0 + 10.0) * s;
                row(RowKind::Category(text), h);
                category = Some(next);
            }
            let name = localized.map_or_else(|| capitalize(&binding.name), str::to_owned);
            let value = match binding.value() {
                BindingValue::Key(key) => key.display_name().to_owned(),
                BindingValue::Axis(min, max) => {
                    format!("{} [red]/[] {}", min.display_name(), max.display_name())
                }
            };
            name_col = name_col.max(width(&name) + 48.0 * s);
            key_col = key_col.max(width(&value).max(90.0 * s) + 20.0 * s);
            rebind_col = 140.0 * s;
            let mut h = 40.0 * s;
            if id != Binding::Menu as usize {
                reset_col = 146.0 * s;
                h += 4.0 * s;
            }
            h = h.max(height(&name)).max(height(&value));
            row(RowKind::Binding { id, name, value }, h);
        }
        row(RowKind::Reset, 54.0 * s);
        // A non-expanding Table centers its preferred size inside the scroll widget.
        // Category and reset rows span all four columns.
        let columns = name_col + key_col + rebind_col + reset_col;
        let extra = (span_width - columns).max(0.0) / 4.0;
        let table_w = span_width.max(columns);
        let widget = self.scroll.layout(pane, [table_w, table_h]);
        let x = widget.x + (widget.width - table_w) / 2.0;
        let mut y = widget.y + (widget.height + table_h) / 2.0 - 10.0 * s;
        self.value_x = x + name_col + extra;
        self.value_width = key_col + extra - 20.0 * s;
        self.rebind_x = self.value_x + key_col + 1.5 * extra;
        for row in &mut self.rows {
            y -= row.bounds.height;
            row.bounds.x = x;
            row.bounds.y = y;
            row.bounds.width = table_w;
        }
    }

    fn binding_button(&self, row: Bounds, reset: bool) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.rebind_x + if reset { 144.0 * s } else { 0.0 },
            row.y + (row.height - 40.0 * s) / 2.0,
            140.0 * s,
            40.0 * s,
        )
    }

    fn reset_button(&self, row: Bounds) -> Bounds {
        Bounds::new(row.x, row.y, row.width, 50.0 * self.frame.scale)
    }

    fn hit(&self, bindings: &[KeyBind]) -> Option<usize> {
        if let Some(capture) = &self.capture {
            return self.frame.hits([
                (MODAL_CANCEL, capture.buttons[0], true),
                (MODAL_ACCEPT, capture.buttons[1], true),
            ]);
        }
        let [x, y] = self.frame.pointer;
        if self.dialog.close.contains(x, y) {
            return Some(0);
        }
        if !self.scroll.area.contains(x, y) {
            return None;
        }
        self.rows.iter().find_map(|row| match &row.kind {
            RowKind::Category(_) => None,
            RowKind::Binding { id, .. } => self.frame.hits([
                (10 + *id * 2, self.binding_button(row.bounds, false), true),
                (
                    11 + *id * 2,
                    self.binding_button(row.bounds, true),
                    *id != Binding::Menu as usize && !bindings[*id].is_default(),
                ),
            ]),
            RowKind::Reset => self.reset_button(row.bounds).contains(x, y).then_some(3),
        })
    }

    fn close_capture(&mut self) {
        let mut capture = self.capture.take().unwrap();
        capture.fade.hide();
        self.closing.push(capture);
        self.frame.pressed = None;
    }

    fn capture_key(&mut self, key: Key) -> Option<ControlsCommand> {
        let capture = self.capture.as_ref()?;
        // The two buttons consume touchDown before the dialog's input listener.
        if matches!(
            key,
            Key::MouseLeft | Key::MouseRight | Key::MouseMiddle | Key::MouseBack | Key::MouseForward
        ) && (cfg!(target_os = "android")
            || capture.buttons.iter().any(|b| b.contains(self.frame.pointer[0], self.frame.pointer[1])))
        {
            return None;
        }
        if key == Key::Scroll && !capture.axis {
            return None;
        }
        let (binding, axis, min) = (capture.binding, capture.axis, capture.min);
        self.close_capture();
        let value = if axis && !key.is_axis() {
            let Some(min) = min else {
                // Save the existing value before opening another dialog for max.
                self.capture = Some(Capture::new(binding, true, Some(key)));
                return Some(ControlsCommand::SaveBinding(binding));
            };
            BindingValue::Axis(min, key)
        } else {
            BindingValue::Key(key)
        };
        Some(ControlsCommand::SetBinding { binding, value })
    }

    fn activate(&mut self, id: usize, bindings: &[KeyBind]) -> Option<ControlsCommand> {
        match id {
            0 => self.hide(),
            3 => return Some(ControlsCommand::ResetBindings),
            MODAL_CANCEL => self.close_capture(),
            MODAL_ACCEPT => {
                let binding = self.capture.as_ref().unwrap().binding;
                self.close_capture();
                return Some(ControlsCommand::SetBinding {
                    binding,
                    value: BindingValue::Key(Key::Unset),
                });
            }
            _ => {
                let binding = (id - 10) / 2;
                if (id - 10) % 2 == 1 {
                    return Some(ControlsCommand::ResetBinding(binding));
                }
                self.capture = Some(Capture::new(binding, bindings[binding].axis, None));
            }
        }
        None
    }

    pub(crate) fn input(
        &mut self,
        input: UiInput,
        bindings: &KeyBindings,
        metrics: &impl TextMetrics,
        scroll_x: f32,
    ) -> Vec<UiAction> {
        let mut actions = Vec::new();
        if self.capture.is_none() {
            if matches!(input, UiInput::PointerDown) {
                let [x, y] = self.frame.pointer;
                self.search_field.input(&UiInput::PointerMoved { x, y }, metrics);
                if !self.search_field.bounds.contains(x, y) {
                    self.search_field.text_input(&TextFieldInput::ImeCancel, metrics);
                    self.search_field.set_focused(false);
                }
            }
            let response = self.search_field.input(&input, metrics);
            if response.changed {
                // KeybindDialog filters committed changes, not the IME candidate.
                self.search = String::from_utf16_lossy(self.search_field.text_utf16());
            }
            for command in response.commands {
                match command {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { .. } => actions.push(
                        UiAction::TextFieldCommand(TextFieldCommand::OnscreenKeyboard(false)),
                    ),
                    command => actions.push(UiAction::TextFieldCommand(command)),
                }
            }
        }
        if let Some(command) = self.input_bindings(input, &bindings.all(), scroll_x) {
            actions.push(UiAction::ControlsCommand(command));
        }
        actions
    }

    fn input_bindings(
        &mut self,
        input: UiInput,
        bindings: &[KeyBind],
        scroll_x: f32,
    ) -> Option<ControlsCommand> {
        match input {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.capture.is_none() && self.scroll.drag(self.frame.pointer) {
                    self.frame.pressed = None;
                }
            }
            UiInput::KeyBindingEvent(key) => return self.capture_key(key),
            UiInput::KeyEscape => {
                if self.capture.is_some() {
                    return self.capture_key(Key::Escape);
                }
                self.hide();
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.hit(bindings);
                if self.capture.is_some() {
                    return self.capture_key(Key::MouseLeft);
                }
                if self.scroll.press(self.frame.pointer, true) {
                    self.frame.pressed = None;
                }
            }
            UiInput::PointerUp => {
                if self.scroll.release(self.frame.pointer) {
                    self.frame.pressed = None;
                }
                if let Some(id) = self.frame.pressed.take()
                    && self.hit(bindings) == Some(id)
                {
                    return self.activate(id, bindings);
                }
            }
            UiInput::PointerRightDown => return self.capture_key(Key::MouseRight),
            UiInput::PointerMiddleDown => return self.capture_key(Key::MouseMiddle),
            UiInput::Scroll { amount } => {
                if self.capture.is_some() {
                    return self.capture_key(Key::Scroll);
                }
                self.scroll.wheel(scroll_x, amount);
            }
            _ => {}
        }
        None
    }

    fn button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        assets: &impl MenuAssetSource,
        id: usize,
        bounds: Bounds,
        label: &str,
        enabled: bool,
    ) {
        if enabled {
            list.cursor_hit(bounds.rect(), Cursor::Hand);
        }
        let [x, y] = self.frame.pointer;
        let over = self.capture.is_none()
            && self.scroll.area.contains(x, y)
            && bounds.contains(x, y);
        let state = if !enabled {
            "disabled"
        } else if over && self.frame.pressed == Some(id) {
            "down"
        } else if over {
            "over"
        } else {
            "up"
        };
        let s = self.frame.scale;
        let style = styles.get("grayt");
        style.drawable(state).unwrap().draw(list, bounds, s, 1.0);
        list.color = style.color(if enabled { "fontColor" } else { "disabledFontColor" }).unwrap();
        let y = bounds.y + bounds.height / 2.0;
        let (pad, left) = if id == 3 {
            let glyph = icon_code("refresh").unwrap();
            let icon = assets.glyph_min_size(glyph, FontKind::Icon);
            let pad = 10.0 * s;
            crate::ui::icon_draw::centered(list, glyph, [bounds.x + pad + icon / 2.0, y]);
            (pad, icon)
        } else {
            (0.0, 0.0)
        };
        list.text_wrapped(
            bundle.resolve(label),
            [bounds.x + (bounds.width + left) / 2.0, y],
            bounds.width - left - 2.0 * pad,
            s,
            align::CENTER,
            FontKind::Default,
        );
    }

    pub(crate) fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        bindings: &KeyBindings,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let start = list.commands.len();
        let f = &self.frame;
        let s = f.scale;
        let style = styles.get("defaultDialog");
        let stage = Bounds::new(0.0, 0.0, f.width, f.height);
        style.drawable("stageBackground").unwrap().draw(list, stage, s, 1.0);
        style.drawable("background").unwrap().draw(list, self.scene, s, 1.0);
        self.dialog.draw_title(list, styles, bundle.resolve("@keybind.title"), metrics);
        list.color = WHITE;
        crate::ui::icon_draw::centered(list, icon_code("zoom").unwrap(), self.zoom);
        self.search_field.draw(list, metrics, 1.0);
        let entries = bindings.all();
        list.push_clip(self.scroll.area.rect());
        for row in &self.rows {
            let b = row.bounds;
            let center = b.y + b.height / 2.0;
            match &row.kind {
                RowKind::Category(text) => {
                    list.color = Color::GRAY;
                    list.text(
                        text.as_str(),
                        [b.x + b.width / 2.0, center + 3.5 * s],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                    list.rect(b.x + 6.0 * s, b.y + 10.0 * s, b.width - 12.0 * s, 3.0 * s);
                }
                RowKind::Binding { id, name, value } => {
                    let entry = &entries[*id];
                    list.color = WHITE;
                    list.text(
                        name.as_str(),
                        [b.x + 8.0 * s, center],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.color = if !entry.axis && entry.value() == BindingValue::Key(Key::Unset) {
                        Color::DARK_GRAY
                    } else {
                        Pal::ACCENT
                    };
                    if entry.axis {
                        list.text_wrapped(
                            value.as_str(),
                            [self.value_x, center],
                            self.value_width,
                            s,
                            align::LEFT,
                            FontKind::Default,
                        );
                    } else {
                        list.text(
                            value.as_str(),
                            [self.value_x, center],
                            s,
                            0.0,
                            align::LEFT,
                            FontKind::Default,
                        );
                    }
                    self.button(
                        list,
                        bundle,
                        styles,
                        assets,
                        10 + *id * 2,
                        self.binding_button(b, false),
                        "@settings.rebind",
                        true,
                    );
                    if *id != Binding::Menu as usize {
                        self.button(
                            list,
                            bundle,
                            styles,
                            assets,
                            11 + *id * 2,
                            self.binding_button(b, true),
                            "@settings.resetKey",
                            !entry.is_default(),
                        );
                    }
                }
                RowKind::Reset => self.button(
                    list,
                    bundle,
                    styles,
                    assets,
                    3,
                    self.reset_button(b),
                    "@settings.reset",
                    true,
                ),
            }
        }
        list.pop_clip();
        self.scroll.draw_bars(list, styles.get("defaultPane"), s, WHITE);
        draw_dialog_button(
            f,
            list,
            styles,
            bundle,
            metrics,
            assets,
            0,
            self.dialog.close,
            "@back",
            Some("left"),
        );
        self.fade.apply(list, start);
        for capture in self.closing.iter().chain(&self.capture) {
            capture.draw(f, list, bundle, styles, &entries, metrics, assets);
        }
        list.reset();
    }
}
