// Source: Arc/arc-core/src/arc/scene/ui/TextField.java
// Source: Arc/arc-core/src/arc/scene/event/ClickListener.java (tap count)
// Source: Arc/arc-core/src/arc/scene/ui/TextArea.java (subclass hooks)
// Source: Arc/backends/backend-sdl/src/arc/backend/sdl/SdlInput.java (handleFieldCandidate)
//! Arc's shared UTF-16 text editor. Offsets are Java char offsets, not UTF-8 bytes.

use std::{
    fmt,
    rc::Rc,
    string::FromUtf16Error,
    sync::atomic::{AtomicU64, Ordering},
};

use super::text_area::AreaState;
use crate::{
    arc::{graphics::Color, util::Time},
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        UiInput,
        element::{Bounds, TextFieldLayout, TextMetrics, WHITE},
        fonts::{icon_code, icon_font},
        menu_builder::MenuAssetSource,
        styles::{Drawable, Style},
    },
};

pub const KEY_REPEAT_INITIAL_MILLIS: u64 = 400;
pub const KEY_REPEAT_MILLIS: u64 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextModifiers {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    pub command: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldKey {
    Left,
    Right,
    Home,
    End,
    Up,
    Down,
    Backspace,
    Delete,
    Enter,
    Tab,
    Insert,
    A,
    C,
    V,
    X,
    Z,
}

/// Native input transport. IME cursor positions, like field positions, are UTF-16 offsets.
#[derive(Clone, Debug, PartialEq)]
pub enum TextFieldInput {
    KeyDown {
        key: TextFieldKey,
        modifiers: TextModifiers,
    },
    KeyUp(TextFieldKey),
    /// Native key release without a TextField editing-key mapping. Arc cancels
    /// its repeat task on every keyUp, including modifiers and printable keys.
    KeyUpOther,
    Modifiers(TextModifiers),
    ClipboardPaste(String),
    ClipboardPasteUtf16 {
        field_id: u64,
        text: Vec<u16>,
    },
    #[cfg(any(target_os = "android", target_os = "ios"))]
    DialogResult {
        field_id: u64,
        text: Option<String>,
    },
    ImePreedit {
        text: String,
        cursor: Option<(usize, usize)>,
    },
    ImeCommit(String),
    ImeCancel,
    NativeFocusLost,
    Tick {
        now_millis: u64,
    },
    PointerClick {
        count: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum TextFieldCommand {
    CopyClipboard(Vec<u16>),
    RequestClipboard { field_id: u64 },
    #[cfg(any(target_os = "android", target_os = "ios"))]
    InputDialog {
        field_id: u64,
        text: Vec<u16>,
        multiline: bool,
        max_length: usize,
    },
    TraverseFocus { backwards: bool },
    OnscreenKeyboard(bool),
    Typed(u16),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextFieldResponse {
    pub handled: bool,
    pub changed: bool,
    pub commands: Vec<TextFieldCommand>,
}

/// Scene traversal supplies flattened, stage-coordinate field entries in child order.
/// `visible` includes ancestor visibility, as in findNextTextField's Group recursion.
#[derive(Clone, Copy, Debug)]
pub struct TextFieldFocusTarget<T> {
    pub id: T,
    pub position: [f32; 2],
    pub visible: bool,
    pub disabled: bool,
    pub focus_traversal: bool,
}

pub fn next_focus<T: Copy + Eq>(
    current: T,
    position: [f32; 2],
    fields: &[TextFieldFocusTarget<T>],
    backwards: bool,
) -> Option<T> {
    let find = |position: [f32; 2]| {
        let mut best: Option<&TextFieldFocusTarget<T>> = None;
        for field in fields {
            if field.id == current || !field.visible || field.disabled || !field.focus_traversal {
                continue;
            }
            let [x, y] = field.position;
            if (y < position[1] || (y == position[1] && x > position[0])) ^ backwards {
                if best.is_none_or(|best| {
                    (y > best.position[1] || (y == best.position[1] && x < best.position[0]))
                        ^ backwards
                }) {
                    best = Some(field);
                }
            }
        }
        best.map(|field| field.id)
    };
    find(position).or_else(|| {
        find(if backwards {
            [f32::from_bits(1); 2]
        } else {
            [f32::MAX; 2]
        })
    })
}
impl TextFieldResponse {
    fn merge(&mut self, other: Self) {
        self.handled |= other.handled;
        self.changed |= other.changed;
        self.commands.extend(other.commands);
    }
}

#[derive(Clone)]
pub enum TextFieldFilter {
    DigitsOnly,
    FloatsOnly,
    Custom(Rc<dyn Fn(&TextField, u16) -> bool>),
}
impl fmt::Debug for TextFieldFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DigitsOnly => "DigitsOnly",
            Self::FloatsOnly => "FloatsOnly",
            Self::Custom(_) => "Custom",
        })
    }
}

/// Insets and minimum sizes are supplied from the same drawable used to draw the field.
#[derive(Clone, Debug)]
pub struct TextFieldBackground {
    pub drawable: Drawable,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    pub min_height: f32,
}

#[derive(Clone, Debug)]
pub struct TextFieldStyle {
    pub font: FontKind,
    pub font_color: Color,
    pub focused_font_color: Option<Color>,
    pub disabled_font_color: Option<Color>,
    pub background: Option<TextFieldBackground>,
    pub focused_background: Option<TextFieldBackground>,
    pub disabled_background: Option<TextFieldBackground>,
    pub invalid_background: Option<TextFieldBackground>,
    pub selection: Option<Drawable>,
    pub cursor: Option<Drawable>,
    pub cursor_width: f32,
    pub message_font: Option<FontKind>,
    pub message_font_color: Color,
}
impl Default for TextFieldStyle {
    fn default() -> Self {
        Self {
            font: FontKind::Default,
            font_color: WHITE,
            focused_font_color: None,
            disabled_font_color: None,
            background: None,
            focused_background: None,
            disabled_background: None,
            invalid_background: None,
            selection: None,
            cursor: None,
            cursor_width: 1.0,
            message_font: None,
            message_font_color: Color {
                r: 0.7,
                g: 0.7,
                b: 0.7,
                a: 1.0,
            },
        }
    }
}

impl TextFieldStyle {
    /// Resolves actual atlas insets and minimum sizes, in the field's UI coordinate scale.
    pub fn from_style(style: &Style, assets: &impl MenuAssetSource, scale: f32) -> Self {
        let background = |name: &str| {
            style.drawable(name).map(|drawable| {
                let (padding, size) = drawable_metrics(drawable, assets, scale);
                TextFieldBackground {
                    drawable: drawable.clone(),
                    left: padding[0],
                    right: padding[1],
                    top: padding[2],
                    bottom: padding[3],
                    min_height: size[1],
                }
            })
        };
        Self {
            font: style.font("font").expect("TextFieldStyle has a font"),
            font_color: style
                .color("fontColor")
                .expect("TextFieldStyle has a font color"),
            focused_font_color: style.color("focusedFontColor"),
            disabled_font_color: style.color("disabledFontColor"),
            background: background("background"),
            focused_background: background("focusedBackground"),
            disabled_background: background("disabledBackground"),
            invalid_background: background("invalidBackground"),
            selection: style.drawable("selection").cloned(),
            cursor: style.drawable("cursor").cloned(),
            cursor_width: style.drawable("cursor").map_or(0.0, |drawable| {
                drawable_metrics(drawable, assets, scale).1[0]
            }),
            message_font: style.font("messageFont"),
            message_font_color: style.color("messageFontColor").unwrap_or(Color {
                r: 0.7,
                g: 0.7,
                b: 0.7,
                a: 1.0,
            }),
        }
    }
}

pub(super) fn drawable_metrics(
    drawable: &Drawable,
    assets: &impl MenuAssetSource,
    scale: f32,
) -> ([f32; 4], [f32; 2]) {
    match drawable {
        Drawable::Actor(_, image) => drawable_metrics(image, assets, scale),
        Drawable::Atlas(name) | Drawable::Tinted(name, _) => {
            let region = assets.region(name);
            (
                assets.drawable_padding(name).map(|value| value * scale),
                [region.width * scale, region.height * scale],
            )
        }
        Drawable::Region(region) => ([0.0; 4], [region.width * scale, region.height * scale]),
        Drawable::Icon(name) => (
            [0.0; 4],
            [assets.glyph_min_size(
                icon_code(name).expect("Styles icon is registered"),
                icon_font(name),
            ); 2],
        ),
        Drawable::Glyph(character, font) => (
            [0.0; 4],
            [assets.glyph_min_size(*character, *font); 2],
        ),
        Drawable::FlatDown => ([0.0; 4], [0.0; 2]),
    }
}

#[derive(Clone, Debug)]
pub struct ImeComposition {
    pub text: Vec<u16>,
    pub cursor: Option<(usize, usize)>,
    real_text: Vec<u16>,
    insertion: usize,
    last_set_revision: u64,
}

type Validator = Rc<dyn Fn(&[u16]) -> bool>;
/// Return false to cancel the Arc ChangeEvent; the editor restores the old text and cursor.
type ChangeListener = Rc<dyn Fn(&[u16], &[u16]) -> bool>;

static NEXT_FIELD_ID: AtomicU64 = AtomicU64::new(1);
struct FieldIdentity(u64);
impl Default for FieldIdentity {
    fn default() -> Self {
        Self(NEXT_FIELD_ID.fetch_add(1, Ordering::Relaxed))
    }
}
impl Clone for FieldIdentity {
    fn clone(&self) -> Self {
        Self::default()
    }
}

#[derive(Clone)]
pub struct TextField {
    identity: FieldIdentity,
    pub(super) text: Vec<u16>,
    pub(super) cursor: usize,
    pub(super) selection_start: usize,
    pub(super) has_selection: bool,
    pub style: TextFieldStyle,
    pub bounds: Bounds,
    pub scale: f32,
    pub disabled: bool,
    pub focus_traversal: bool,
    pub only_font_chars: bool,
    pub max_length: usize,
    pub password_mode: bool,
    pub password_character: u16,
    pub programmatic_change_events: bool,
    pub message_text: Option<String>,
    pub alignment: i32,
    pub blink_millis: u64,
    pub continuous_rendering: bool,
    pub mobile: bool,
    pub mac: bool,
    pub filter: Option<TextFieldFilter>,
    validator: Option<Validator>,
    change_listener: Option<ChangeListener>,
    pub(super) area: Option<AreaState>,
    pub(super) layout: TextFieldLayout,
    pub(super) display_text: Vec<u16>,
    pub(super) text_height: f32,
    pub(super) render_offset: f32,
    pub(super) text_offset: f32,
    visible_start: usize,
    visible_end: usize,
    selection_x: f32,
    selection_width: f32,
    focused: bool,
    pointer: [f32; 2],
    dragging: bool,
    last_tap_nanos: i64,
    tap_count: u32,
    undo_text: Vec<u16>,
    last_change_time: u64,
    now_millis: u64,
    last_blink: u64,
    cursor_on: bool,
    modifiers: TextModifiers,
    repeat: Option<(TextFieldKey, u64)>,
    text_revision: u64,
    pub composition: Option<ImeComposition>,
}

impl fmt::Debug for TextField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextField")
            .field("text", &self.text)
            .field("cursor", &self.cursor)
            .field("selection_start", &self.selection_start)
            .field("has_selection", &self.has_selection)
            .field("focused", &self.focused)
            .field("area", &self.area)
            .finish()
    }
}

impl Default for TextField {
    fn default() -> Self {
        Self {
            identity: FieldIdentity::default(),
            text: Vec::new(),
            cursor: 0,
            selection_start: 0,
            has_selection: false,
            style: TextFieldStyle::default(),
            bounds: Bounds::new(0.0, 0.0, 150.0, 0.0),
            scale: 1.0,
            disabled: false,
            focus_traversal: true,
            only_font_chars: true,
            max_length: 0,
            password_mode: false,
            password_character: 149,
            programmatic_change_events: false,
            message_text: None,
            alignment: align::LEFT,
            blink_millis: 320,
            continuous_rendering: true,
            mobile: cfg!(any(target_os = "android", target_os = "ios")),
            mac: cfg!(target_os = "macos"),
            filter: None,
            validator: None,
            change_listener: None,
            area: None,
            layout: TextFieldLayout {
                positions: vec![0.0],
                font_offset: 0.0,
                cursor_x: 0.0,
                cap_height: 0.0,
                descent: 0.0,
                line_height: 0.0,
            },
            display_text: Vec::new(),
            text_height: 0.0,
            render_offset: 0.0,
            text_offset: 0.0,
            visible_start: 0,
            visible_end: 0,
            selection_x: 0.0,
            selection_width: 0.0,
            focused: false,
            pointer: [0.0; 2],
            dragging: false,
            last_tap_nanos: 0,
            tap_count: 0,
            undo_text: Vec::new(),
            last_change_time: 0,
            now_millis: 0,
            last_blink: 0,
            cursor_on: true,
            modifiers: TextModifiers::default(),
            repeat: None,
            text_revision: 0,
            composition: None,
        }
    }
}

impl TextField {
    pub fn instance_id(&self) -> u64 {
        self.identity.0
    }
    pub fn new(text: &str, metrics: &impl TextMetrics) -> Self {
        let mut field = Self::default();
        field.set_text(text, metrics);
        field.prepare(metrics);
        field.bounds.height = field.pref_height();
        field
    }
    pub fn text_utf16(&self) -> &[u16] {
        &self.text
    }
    pub fn text(&self) -> Result<String, FromUtf16Error> {
        String::from_utf16(&self.text)
    }
    pub fn cursor_position(&self) -> usize {
        self.cursor
    }
    pub fn selection_start(&self) -> usize {
        self.selection_start
    }
    pub fn has_selection(&self) -> bool {
        self.has_selection
    }
    pub fn selection_utf16(&self) -> &[u16] {
        if self.has_selection {
            &self.text[self.cursor.min(self.selection_start)..self.cursor.max(self.selection_start)]
        } else {
            &[]
        }
    }
    pub fn selection(&self) -> Result<String, FromUtf16Error> {
        String::from_utf16(self.selection_utf16())
    }
    pub fn set_validator(&mut self, validator: Option<Validator>) {
        self.validator = validator;
    }
    pub fn set_change_listener(&mut self, listener: Option<ChangeListener>) {
        self.change_listener = listener;
    }
    pub fn is_valid(&self) -> bool {
        self.validator
            .as_ref()
            .is_none_or(|check| check(&self.text))
    }
    pub fn focused(&self) -> bool {
        self.focused
    }
    /// Scene keyboard-focus loss cancels the original KeyRepeatTask.
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        if self.instance_id() == field_id {
            self.repeat = None;
        }
    }
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if !focused {
            self.repeat = None;
            self.dragging = false;
        }
    }
    pub fn clear_selection(&mut self) {
        self.has_selection = false;
    }
    pub fn set_cursor_position(&mut self, cursor: usize) {
        self.clear_selection();
        self.cursor = cursor.min(self.text.len());
        self.update_current_line();
    }
    pub fn set_selection(&mut self, start: usize, end: usize) {
        let start = start.min(self.text.len());
        let end = end.min(self.text.len());
        if start == end {
            self.clear_selection();
            return;
        }
        self.has_selection = true;
        self.selection_start = start.min(end);
        self.cursor = start.max(end);
        self.update_current_line();
    }
    pub fn select_all(&mut self) {
        self.set_selection(0, self.text.len());
    }
    pub fn set_text(&mut self, text: &str, metrics: &impl TextMetrics) -> bool {
        self.set_text_utf16(&text.encode_utf16().collect::<Vec<_>>(), metrics)
    }
    pub fn set_text_utf16(&mut self, text: &[u16], metrics: &impl TextMetrics) -> bool {
        if self.text == text {
            return false;
        }
        self.clear_selection();
        let old_revision = self.text_revision;
        let old = std::mem::take(&mut self.text);
        self.cursor = 0;
        self.paste_utf16(text, false, metrics);
        let changed = if self.programmatic_change_events {
            let new = std::mem::take(&mut self.text);
            self.text = old;
            self.change_text(new)
        } else {
            self.text != old
        };
        if changed {
            self.text_revision += 1;
        } else {
            self.text_revision = old_revision;
        }
        self.cursor = 0;
        self.update_display(metrics);
        changed
    }
    pub fn append_text(&mut self, text: &str, metrics: &impl TextMetrics) -> bool {
        self.clear_selection();
        self.cursor = self.text.len();
        self.paste_utf16(
            &text.encode_utf16().collect::<Vec<_>>(),
            self.programmatic_change_events,
            metrics,
        )
    }
    pub fn clear_text(&mut self, metrics: &impl TextMetrics) -> bool {
        self.set_text("", metrics)
    }
    fn accepts(&self, c: u16) -> bool {
        match &self.filter {
            None => true,
            Some(TextFieldFilter::DigitsOnly) => java_digit(c),
            Some(TextFieldFilter::FloatsOnly) => {
                java_digit(c) || (c == 46 && !self.text.contains(&46))
            }
            Some(TextFieldFilter::Custom(filter)) => filter(self, c),
        }
    }
    fn within_max_length(&self, length: usize) -> bool {
        self.max_length == 0 || length < self.max_length
    }
    fn change_text(&mut self, new: Vec<u16>) -> bool {
        if new == self.text {
            return false;
        }
        if self
            .change_listener
            .as_ref()
            .is_some_and(|listener| !listener(&self.text, &new))
        {
            return false;
        }
        self.text = new;
        self.text_revision += 1;
        true
    }
    pub fn copy(&self) -> Option<Vec<u16>> {
        (self.has_selection && !self.password_mode).then(|| self.selection_utf16().to_vec())
    }
    pub fn cut(&mut self, fire_change: bool, metrics: &impl TextMetrics) -> TextFieldResponse {
        let mut response = TextFieldResponse {
            handled: true,
            ..Default::default()
        };
        if let Some(content) = self.copy() {
            response
                .commands
                .push(TextFieldCommand::CopyClipboard(content));
            let old = self.text.clone();
            self.delete_selection(fire_change);
            response.changed = old != self.text;
            self.update_display(metrics);
        }
        response
    }
    fn delete_selection(&mut self, fire_change: bool) {
        let start = self.selection_start.min(self.cursor);
        let end = self.selection_start.max(self.cursor);
        let mut new = self.text.clone();
        new.drain(start..end);
        if fire_change {
            self.change_text(new);
        } else {
            if self.text != new {
                self.text_revision += 1;
            }
            self.text = new;
        }
        self.clear_selection();
        self.cursor = start;
    }
    pub fn paste(&mut self, text: &str, fire_change: bool, metrics: &impl TextMetrics) -> bool {
        self.paste_utf16(
            &text.encode_utf16().collect::<Vec<_>>(),
            fire_change,
            metrics,
        )
    }
    pub fn paste_utf16(
        &mut self,
        content: &[u16],
        fire_change: bool,
        metrics: &impl TextMetrics,
    ) -> bool {
        let old = self.text.clone();
        let length = self.text.len() - self.selection_utf16().len();
        let mut insertion = Vec::new();
        for &c in content {
            if !self.within_max_length(length + insertion.len()) {
                break;
            }
            if c == 13 {
                continue;
            }
            if !(self.area.is_some() && c == 10) {
                if c == 10
                    || (self.only_font_chars && !metrics.has_glyph(c, self.style.font))
                    || !self.accepts(c)
                {
                    continue;
                }
            }
            insertion.push(c);
        }
        if self.has_selection {
            self.delete_selection(fire_change);
        }
        let mut new = self.text.clone();
        new.splice(self.cursor..self.cursor, insertion.iter().copied());
        if fire_change {
            self.change_text(new);
        } else {
            if self.text != new {
                self.text_revision += 1;
            }
            self.text = new;
        }
        self.cursor = (self.cursor + insertion.len()).min(self.text.len());
        self.update_display(metrics);
        old != self.text
    }

    pub fn prepare(&mut self, metrics: &impl TextMetrics) {
        self.update_display(metrics);
    }
    pub fn set_bounds(&mut self, bounds: Bounds, metrics: &impl TextMetrics) {
        self.bounds = bounds;
        self.update_display(metrics);
    }
    pub fn pref_width(&self) -> f32 {
        150.0
    }
    pub fn pref_height(&self) -> f32 {
        if let Some(area) = &self.area {
            if area.pref_rows > 0.0 {
                let height = self.text_height * area.pref_rows;
                return self.style.background.as_ref().map_or(height, |bg| {
                    (height + bg.bottom + bg.top).max(bg.min_height)
                });
            }
        }
        let mut padding = 0.0_f32;
        let mut minimum = 0.0_f32;
        for bg in [
            &self.style.background,
            &self.style.focused_background,
            &self.style.disabled_background,
        ]
        .into_iter()
        .flatten()
        {
            padding = padding.max(bg.top + bg.bottom);
            minimum = minimum.max(bg.min_height);
        }
        (padding + self.text_height).max(minimum)
    }
    pub(super) fn background(&self) -> Option<&TextFieldBackground> {
        if self.disabled && self.style.disabled_background.is_some() {
            self.style.disabled_background.as_ref()
        } else if !self.is_valid() && self.style.invalid_background.is_some() {
            self.style.invalid_background.as_ref()
        } else if self.focused && self.style.focused_background.is_some() {
            self.style.focused_background.as_ref()
        } else {
            self.style.background.as_ref()
        }
    }
    pub(super) fn update_display(&mut self, metrics: &impl TextMetrics) {
        let mask =
            self.password_mode && metrics.has_glyph(self.password_character, self.style.font);
        self.display_text = self
            .text
            .iter()
            .map(|&c| {
                if mask {
                    self.password_character
                } else if metrics.has_glyph(c, self.style.font) {
                    c
                } else {
                    32
                }
            })
            .collect();
        let measured: Vec<_> = self
            .display_text
            .iter()
            .map(|&c| if c == 10 || c == 13 { 32 } else { c })
            .collect();
        self.layout = metrics.text_field_layout(&measured, self.style.font, self.scale);
        self.text_height = self.layout.cap_height - self.layout.descent * 2.0;
        self.selection_start = self.selection_start.min(self.text.len());
        self.calculate_offsets();
        if self.area.is_some() {
            self.calculate_lines(metrics);
        }
    }
    fn calculate_offsets(&mut self) {
        let visible_width =
            self.bounds.width - self.background().map_or(0.0, |bg| bg.left + bg.right);
        let positions = &self.layout.positions;
        self.cursor = self.cursor.min(positions.len() - 1);
        let distance = positions[self.cursor.saturating_sub(1)] + self.render_offset;
        if distance <= 0.0 {
            self.render_offset -= distance;
        } else {
            let min_x = positions[(self.cursor + 1).min(positions.len() - 1)] - visible_width;
            if -self.render_offset < min_x {
                self.render_offset = -min_x;
            }
        }
        let width = positions[positions.len() - 1];
        let mut max_offset = 0.0;
        for &x in positions[..positions.len() - 1].iter().rev() {
            if width - x > visible_width {
                break;
            }
            max_offset = x;
        }
        if -self.render_offset > max_offset {
            self.render_offset = -max_offset;
        }
        self.visible_start = 0;
        let mut start_x = 0.0;
        for (i, &x) in positions.iter().enumerate() {
            if x >= -self.render_offset {
                self.visible_start = i;
                start_x = x;
                break;
            }
        }
        let length = self.display_text.len().min(positions.len() - 1);
        self.visible_end = length.min(self.cursor + 1);
        while self.visible_end <= length && positions[self.visible_end] <= start_x + visible_width {
            self.visible_end += 1;
        }
        self.visible_end = self.visible_end.saturating_sub(1);
        self.text_offset = if self.alignment & align::LEFT == 0 {
            let offset = visible_width - (positions[self.visible_end] - start_x);
            if self.alignment & align::CENTER != 0 {
                (offset * 0.5).round()
            } else {
                offset
            }
        } else {
            start_x + self.render_offset
        };
        if self.has_selection {
            let min = self.cursor.min(self.selection_start);
            let max = self.cursor.max(self.selection_start);
            self.selection_x =
                (positions[min] - positions[self.visible_start]).max(-self.text_offset);
            let max_x = (positions[max] - positions[self.visible_start])
                .min(visible_width - self.text_offset);
            self.selection_width = max_x - self.selection_x - self.layout.cursor_x;
        }
    }

    fn reset_blink(&mut self) {
        self.last_blink = 0;
        self.cursor_on = false;
    }
    pub fn cursor_visible(&self) -> bool {
        self.focused && !self.disabled && (!self.continuous_rendering || self.cursor_on)
    }
    fn word_under_cursor(&self, at: usize) -> (usize, usize) {
        if at >= self.text.len() {
            return (self.text.len(), 0);
        }
        let mut left = at;
        let mut right = at;
        while right < self.text.len() && java_word(self.text[right]) {
            right += 1;
        }
        while left > 0 && java_word(self.text[left - 1]) {
            left -= 1;
        }
        (left, right)
    }
    fn letter_under_cursor(&self, x: f32) -> usize {
        if let Some(area) = &self.area {
            if area.lines.is_empty() {
                return 0;
            }
            if area.cursor_line >= area.lines.len() {
                return self.text.len();
            }
            let (start, end) = area.lines[area.cursor_line];
            let x = x + self.layout.positions[start];
            let mut i = start;
            while i < end && self.layout.positions[i] <= x {
                i += 1;
            }
            if i > 0 && self.layout.positions[i] - x <= x - self.layout.positions[i - 1] {
                i
            } else {
                i.saturating_sub(1)
            }
        } else {
            let x = x - self.text_offset - self.layout.font_offset
                + self.layout.cursor_x
                + self.layout.positions[self.visible_start];
            for i in 1..self.layout.positions.len() {
                if self.layout.positions[i] > x {
                    return if self.layout.positions[i] - x <= x - self.layout.positions[i - 1] {
                        i
                    } else {
                        i - 1
                    };
                }
            }
            self.layout.positions.len() - 1
        }
    }
    fn position_pointer(&mut self) {
        self.reset_blink();
        // TextAreaListener.setCursorPosition in Arc uses style.background
        // directly (rather than the focused/invalid drawable selected by
        // TextField.getBackgroundDrawable).
        let pointer_background = if self.area.is_some() {
            self.style.background.as_ref()
        } else {
            self.background()
        };
        let (left, top) = pointer_background.map_or((0.0, 0.0), |bg| (bg.left, bg.top));
        let x = self.pointer[0] - self.bounds.x - left;
        // TextArea's click listener measures the text origin below the
        // background's top inset. Keep pointer-to-line conversion in the same
        // coordinate system as draw_text/cursor rendering.
        if let Some(area) = &mut self.area {
            area.move_offset = None;
            let height = self.bounds.height - top;
            let y = self.pointer[1] - self.bounds.y - top;
            let line = ((height - y) / self.layout.line_height).floor() as isize
                + area.first_line as isize;
            let last = area.total_lines(&self.text).saturating_sub(1);
            area.cursor_line = (line.max(0) as usize).min(last).clamp(
                area.first_line,
                area.first_line + area.lines_showing.saturating_sub(1),
            );
        }
        self.cursor = self.letter_under_cursor(if self.area.is_some() { x.max(0.0) } else { x });
        self.update_current_line();
    }

    pub fn input(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> TextFieldResponse {
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [*x, *y];
                if self.dragging {
                    self.position_pointer();
                }
                TextFieldResponse {
                    handled: self.dragging,
                    ..Default::default()
                }
            }
            UiInput::PointerDown if self.bounds.contains(self.pointer[0], self.pointer[1]) => {
                if self.disabled || self.composition.is_some() {
                    return TextFieldResponse {
                        handled: true,
                        ..Default::default()
                    };
                }
                self.set_focused(true);
                self.dragging = true;
                self.position_pointer();
                self.selection_start = self.cursor;
                self.has_selection = true;
                TextFieldResponse {
                    handled: true,
                    #[cfg(not(any(target_os = "android", target_os = "ios")))]
                    commands: vec![TextFieldCommand::OnscreenKeyboard(true)],
                    ..Default::default()
                }
            }
            UiInput::PointerUp if self.dragging => {
                self.dragging = false;
                if self.selection_start == self.cursor {
                    self.has_selection = false;
                }
                // ClickListener counts completed clicks on this actor, not
                // arbitrary scene touches or drags ending outside the field.
                if self.bounds.contains(self.pointer[0], self.pointer[1]) {
                    let now = Time::nanos();
                    if now - self.last_tap_nanos > 400_000_000 {
                        self.tap_count = 0;
                    }
                    self.tap_count = self.tap_count.wrapping_add(1);
                    self.last_tap_nanos = now;
                    return self.text_input(
                        &TextFieldInput::PointerClick { count: self.tap_count },
                        metrics,
                    );
                }
                TextFieldResponse {
                    handled: true,
                    ..Default::default()
                }
            }
            UiInput::TextField(event) => self.text_input(event, metrics),
            _ if !self.focused || self.disabled => TextFieldResponse::default(),
            UiInput::Text(text) => {
                let mut response = TextFieldResponse::default();
                for c in text.encode_utf16() {
                    response.merge(self.typed(c, metrics));
                }
                response
            }
            UiInput::SelectAll => {
                self.select_all();
                TextFieldResponse {
                    handled: true,
                    ..Default::default()
                }
            }
            UiInput::KeyBackspace => self.typed(8, metrics),
            UiInput::KeyDelete => self.typed(127, metrics),
            UiInput::KeyEnter | UiInput::KeyShiftEnter => self.typed(10, metrics),
            UiInput::KeyTab => self.typed(9, metrics),
            UiInput::KeyLeft => {
                self.key_down(TextFieldKey::Left, TextModifiers::default(), metrics)
            }
            UiInput::KeyRight => {
                self.key_down(TextFieldKey::Right, TextModifiers::default(), metrics)
            }
            UiInput::KeyHome => {
                self.key_down(TextFieldKey::Home, TextModifiers::default(), metrics)
            }
            UiInput::KeyEnd => self.key_down(TextFieldKey::End, TextModifiers::default(), metrics),
            UiInput::KeyUp => self.key_down(TextFieldKey::Up, TextModifiers::default(), metrics),
            UiInput::KeyDown => {
                self.key_down(TextFieldKey::Down, TextModifiers::default(), metrics)
            }
            _ => TextFieldResponse::default(),
        }
    }
    pub fn text_input(
        &mut self,
        event: &TextFieldInput,
        metrics: &impl TextMetrics,
    ) -> TextFieldResponse {
        if let TextFieldInput::Tick { now_millis } = event {
            self.now_millis = *now_millis;
            if self.now_millis.saturating_sub(self.last_blink) > self.blink_millis {
                self.cursor_on = !self.cursor_on;
                self.last_blink = self.now_millis;
            }
            let mut response = TextFieldResponse::default();
            if self.focused && !self.disabled && self.composition.is_none() {
                while let Some((key, deadline)) = self.repeat {
                    if self.now_millis < deadline {
                        break;
                    }
                    response.merge(self.key_down(key, self.modifiers, metrics));
                    self.repeat = Some((key, deadline + KEY_REPEAT_MILLIS));
                }
            }
            return response;
        }
        if !self.focused || self.disabled {
            return TextFieldResponse::default();
        }
        match event {
            TextFieldInput::KeyDown { key, modifiers } => self.key_down(*key, *modifiers, metrics),
            TextFieldInput::Modifiers(modifiers) => {
                self.modifiers = *modifiers;
                TextFieldResponse::default()
            }
            TextFieldInput::KeyUp(_) | TextFieldInput::KeyUpOther => {
                self.repeat = None;
                TextFieldResponse {
                    handled: true,
                    ..Default::default()
                }
            }
            TextFieldInput::ClipboardPaste(text) => {
                let changed = self.paste(text, true, metrics);
                TextFieldResponse {
                    handled: true,
                    changed,
                    ..Default::default()
                }
            }
            TextFieldInput::ClipboardPasteUtf16 { field_id, text } => {
                if *field_id != self.instance_id() {
                    return TextFieldResponse::default();
                }
                let changed = self.paste_utf16(text, true, metrics);
                TextFieldResponse {
                    handled: true,
                    changed,
                    ..Default::default()
                }
            }
            #[cfg(any(target_os = "android", target_os = "ios"))]
            TextFieldInput::DialogResult { field_id, text } => {
                if *field_id != self.instance_id() {
                    return TextFieldResponse::default();
                }
                if let Some(text) = text {
                    // Arc's accepted listener performs programmatic edits, then
                    // fires change() even for a submission equal to the old text.
                    let old = self.change_listener.as_ref().map(|_| self.text.clone());
                    self.clear_text(metrics);
                    self.append_text(text, metrics);
                    if let (Some(listener), Some(old)) = (&self.change_listener, old) {
                        listener(&old, &self.text);
                    }
                } else {
                    self.set_focused(false);
                }
                TextFieldResponse {
                    handled: true,
                    changed: text.is_some(),
                    ..Default::default()
                }
            }
            TextFieldInput::ImePreedit { text, cursor } => {
                self.ime_candidate(&text.encode_utf16().collect::<Vec<_>>(), *cursor, metrics)
            }
            TextFieldInput::ImeCommit(text) => {
                let mut response = TextFieldResponse::default();
                for c in text.encode_utf16() {
                    response.merge(self.typed(c, metrics));
                }
                response.merge(self.ime_candidate(&[], None, metrics));
                response
            }
            TextFieldInput::ImeCancel => self.ime_candidate(&[], None, metrics),
            TextFieldInput::NativeFocusLost => {
                self.repeat = None;
                self.ime_candidate(&[], None, metrics)
            }
            TextFieldInput::PointerClick { count } => {
                if self.composition.is_none() {
                    match count % 4 {
                        0 => self.clear_selection(),
                        2 => {
                            let (start, end) = self.word_under_cursor(self.cursor);
                            self.set_selection(start, end);
                        }
                        3 => self.select_all(),
                        _ => {}
                    }
                    #[cfg(any(target_os = "android", target_os = "ios"))]
                    return TextFieldResponse {
                        handled: true,
                        commands: vec![TextFieldCommand::InputDialog {
                            field_id: self.instance_id(),
                            text: self.text.clone(),
                            multiline: self.area.is_some(),
                            max_length: self.max_length,
                        }],
                        ..Default::default()
                    };
                }
                TextFieldResponse {
                    handled: true,
                    ..Default::default()
                }
            }
            TextFieldInput::Tick { .. } => unreachable!(),
        }
    }
    fn ime_candidate(
        &mut self,
        text: &[u16],
        cursor: Option<(usize, usize)>,
        metrics: &impl TextMetrics,
    ) -> TextFieldResponse {
        if self
            .composition
            .as_ref()
            .is_some_and(|data| data.last_set_revision != self.text_revision)
        {
            self.composition = None;
        }
        if text.is_empty() {
            if let Some(data) = self.composition.take() {
                self.set_text_utf16(&data.real_text, metrics);
                self.clear_selection();
                self.set_cursor_position(data.insertion);
            }
            return TextFieldResponse {
                handled: true,
                ..Default::default()
            };
        }
        let mut data = self.composition.take().unwrap_or_else(|| ImeComposition {
            text: Vec::new(),
            cursor: None,
            real_text: self.text.clone(),
            insertion: self.cursor,
            last_set_revision: self.text_revision,
        });
        let mut target = data.real_text.clone();
        let insert = data.insertion.min(target.len());
        target.splice(insert..insert, text.iter().copied());
        self.set_text_utf16(&target, metrics);
        self.set_selection(data.insertion, data.insertion + text.len());
        // SdlInput intentionally ignores candidate start/length: TextField cannot
        // keep a caret inside an independent selection. Retain them for the IME host.
        data.text = text.to_vec();
        data.cursor = cursor;
        data.last_set_revision = self.text_revision;
        self.composition = Some(data);
        self.repeat = None;
        TextFieldResponse {
            handled: true,
            ..Default::default()
        }
    }
    fn typed(&mut self, c: u16, metrics: &impl TextMetrics) -> TextFieldResponse {
        let mut response = TextFieldResponse {
            handled: true,
            ..Default::default()
        };
        if self.disabled || !self.focused {
            response.handled = false;
            return response;
        }
        if [8, 9, 10, 13, 127].contains(&c) {
            if self.composition.is_some() {
                return response;
            }
        } else if c < 32 {
            response.handled = false;
            return response;
        }
        if self.mac && self.modifiers.command {
            return response;
        }
        if self.focus_traversal
            && (c == 9 || (self.mobile && self.area.is_none() && (c == 10 || c == 13)))
        {
            response.commands.push(TextFieldCommand::TraverseFocus {
                backwards: self.modifiers.shift,
            });
        } else {
            let remove = c == 8 || c == 127;
            let enter = c == 10 || c == 13;
            let add = if enter {
                self.area.is_some()
            } else {
                !self.only_font_chars || metrics.has_glyph(c, self.style.font)
            };
            if add || remove {
                let old = self.text.clone();
                let old_cursor = self.cursor;
                let old_revision = self.text_revision;
                if self.has_selection {
                    self.delete_selection(false);
                } else if c == 8 && self.cursor > 0 {
                    self.cursor -= 1;
                    self.text.remove(self.cursor);
                    self.render_offset = 0.0;
                } else if c == 127 && self.cursor < self.text.len() {
                    self.text.remove(self.cursor);
                }
                if add && !remove {
                    if !self.accepts(c) || !self.within_max_length(self.text.len()) {
                        self.update_display(metrics);
                        return response;
                    }
                    self.text.insert(self.cursor, if enter { 10 } else { c });
                    self.cursor += 1;
                }
                let new = std::mem::replace(&mut self.text, old.clone());
                if self.change_text(new) {
                    if self.now_millis.saturating_sub(self.last_change_time) > 750 {
                        self.undo_text = old;
                    }
                    self.last_change_time = self.now_millis;
                    response.changed = true;
                } else {
                    self.cursor = old_cursor;
                    self.text_revision = old_revision;
                }
                self.update_display(metrics);
            }
        }
        self.show_cursor();
        response.commands.push(TextFieldCommand::Typed(c));
        response
    }
    fn key_down(
        &mut self,
        key: TextFieldKey,
        modifiers: TextModifiers,
        metrics: &impl TextMetrics,
    ) -> TextFieldResponse {
        let mut response = TextFieldResponse {
            handled: true,
            ..Default::default()
        };
        if self.disabled || !self.focused {
            response.handled = false;
            return response;
        }
        if self.composition.is_some() {
            return response;
        }
        self.reset_blink();
        self.modifiers = modifiers;
        let control = (modifiers.control || (self.mac && modifiers.command)) && !modifiers.alt;
        let jump = control && !self.password_mode;
        let mut repeat = false;
        if control {
            match key {
                TextFieldKey::V => {
                    response.commands.push(TextFieldCommand::RequestClipboard {
                        field_id: self.instance_id(),
                    });
                    repeat = true;
                }
                TextFieldKey::C | TextFieldKey::Insert => {
                    if let Some(text) = self.copy() {
                        response
                            .commands
                            .push(TextFieldCommand::CopyClipboard(text));
                    }
                    return response;
                }
                TextFieldKey::X => return self.cut(true, metrics),
                TextFieldKey::A => {
                    self.select_all();
                    return response;
                }
                TextFieldKey::Z => {
                    let old = self.text.clone();
                    let undo = self.undo_text.clone();
                    response.changed = self.set_text_utf16(&undo, metrics);
                    self.undo_text = old;
                    return response;
                }
                _ => {}
            }
        }
        if modifiers.shift && key == TextFieldKey::Insert {
            response.commands.push(TextFieldCommand::RequestClipboard {
                field_id: self.instance_id(),
            });
        }
        if modifiers.shift && key == TextFieldKey::Delete {
            return self.cut(true, metrics);
        }
        let old_cursor = self.cursor;
        let movement = match key {
            TextFieldKey::Left | TextFieldKey::Right => {
                self.move_cursor(key == TextFieldKey::Right, jump);
                repeat = true;
                true
            }
            TextFieldKey::Home => {
                self.go_home(jump);
                true
            }
            TextFieldKey::End => {
                self.go_end(jump);
                true
            }
            TextFieldKey::Up | TextFieldKey::Down if self.area.is_some() => {
                let line = self.area.as_ref().unwrap().cursor_line as isize
                    + if key == TextFieldKey::Down { 1 } else { -1 };
                self.move_cursor_line(line);
                repeat = true;
                true
            }
            TextFieldKey::Backspace => return self.typed(8, metrics),
            TextFieldKey::Delete => return self.typed(127, metrics),
            TextFieldKey::Enter => return self.typed(10, metrics),
            TextFieldKey::Tab => return self.typed(9, metrics),
            _ => false,
        };
        if movement {
            if modifiers.shift {
                if !self.has_selection {
                    self.selection_start = old_cursor;
                    self.has_selection = true;
                }
            } else {
                self.clear_selection();
            }
        }
        if let Some(area) = &mut self.area {
            if !matches!(key, TextFieldKey::Up | TextFieldKey::Down) {
                area.move_offset = None;
            }
        }
        if repeat && self.repeat.is_none_or(|(old, _)| old != key) {
            self.repeat = Some((key, self.now_millis + KEY_REPEAT_INITIAL_MILLIS));
        }
        self.calculate_offsets();
        self.show_cursor();
        response
    }
    fn continue_cursor(&self, index: usize) -> bool {
        if !java_word(self.text[index]) {
            return false;
        }
        if let Some(area) = &self.area {
            let flat: Vec<_> = area.lines.iter().flat_map(|&(a, b)| [a, b]).collect();
            let pos = flat
                .iter()
                .position(|&value| index <= value)
                .unwrap_or(flat.len());
            pos >= flat.len().saturating_sub(2)
                || flat[pos + 1] != index
                || flat[pos + 1] == flat[pos + 2]
        } else {
            true
        }
    }
    fn move_cursor(&mut self, forward: bool, jump: bool) {
        if let Some(area) = &mut self.area {
            let flat: Vec<_> = area.lines.iter().flat_map(|&(a, b)| [a, b]).collect();
            let index = area.cursor_line as isize * 2 + if forward { 1 } else { -1 };
            if index >= 0
                && (index as usize + 1) < flat.len()
                && flat[index as usize] == self.cursor
                && flat[index as usize + 1] == self.cursor
            {
                area.cursor_line =
                    (area.cursor_line as isize + if forward { 1 } else { -1 }) as usize;
                if !jump {
                    self.show_cursor();
                    return;
                }
            }
        }
        loop {
            if forward {
                if self.cursor == self.text.len() {
                    break;
                }
                self.cursor += 1;
            } else {
                if self.cursor == 0 {
                    break;
                }
                self.cursor -= 1;
            }
            if !jump
                || self.cursor == 0
                || self.cursor == self.text.len()
                || !self.continue_cursor(if forward {
                    self.cursor
                } else {
                    self.cursor - 1
                })
            {
                break;
            }
        }
        self.update_current_line();
    }
    fn go_home(&mut self, jump: bool) {
        if let Some(area) = &self.area {
            if jump {
                self.cursor = 0;
            } else if let Some(&(start, _)) = area.lines.get(area.cursor_line) {
                self.cursor = start;
            }
        } else {
            self.cursor = 0;
        }
    }
    fn go_end(&mut self, jump: bool) {
        if let Some(area) = &self.area {
            if jump || area.cursor_line >= area.total_lines(&self.text) {
                self.cursor = self.text.len();
            } else if let Some(&(_, end)) = area.lines.get(area.cursor_line) {
                self.cursor = end;
            }
        } else {
            self.cursor = self.text.len();
        }
    }

    pub fn draw(&mut self, list: &mut DrawList, metrics: &impl TextMetrics, parent_alpha: f32) {
        list.cursor_hit(self.bounds.rect(), crate::ui::fonts::Cursor::Ibeam);
        self.update_display(metrics);
        if !self.focused {
            self.repeat = None;
        }
        let background = self.background().cloned();
        if let Some(bg) = &background {
            bg.drawable
                .draw(list, self.bounds, self.scale, parent_alpha);
        }
        let left = background.as_ref().map_or(0.0, |bg| bg.left);
        let right = background.as_ref().map_or(0.0, |bg| bg.right);
        let bottom = background.as_ref().map_or(0.0, |bg| bg.bottom);
        let top = background.as_ref().map_or(0.0, |bg| bg.top);
        let old_markup = list.text_markup;
        list.text_markup = false;
        let x = self.bounds.x + left;
        let y = self.bounds.y
            + if self.area.is_some() {
                self.bounds.height - top
            } else {
                self.text_height / 2.0
                    + self.layout.descent
                    + (self.bounds.height - top - bottom) / 2.0
                    + bottom
            };
        list.push_clip(
            Bounds::new(
                x,
                self.bounds.y + bottom,
                self.bounds.width - left - right,
                self.bounds.height - bottom - top,
            )
            .rect(),
        );
        if self.focused && self.has_selection {
            if let Some(selection) = &self.style.selection {
                if let Some(area) = &self.area {
                    let min = self.cursor.min(self.selection_start);
                    let max = self.cursor.max(self.selection_start);
                    for (line, &(start, end)) in area
                        .lines
                        .iter()
                        .enumerate()
                        .skip(area.first_line)
                        .take(area.lines_showing)
                    {
                        if max < start || min > end {
                            continue;
                        }
                        let a = start.max(min);
                        let b = end.min(max);
                        selection.draw(
                            list,
                            Bounds::new(
                                x + self.layout.positions[a] - self.layout.positions[start]
                                    + self.layout.font_offset,
                                y - self.text_height
                                    - self.layout.descent
                                    - (line - area.first_line) as f32 * self.layout.line_height,
                                self.layout.positions[b] - self.layout.positions[a],
                                self.layout.line_height,
                            ),
                            self.scale,
                            parent_alpha,
                        );
                    }
                } else {
                    selection.draw(
                        list,
                        Bounds::new(
                            x + self.text_offset + self.selection_x + self.layout.font_offset,
                            y - self.text_height - self.layout.descent,
                            self.selection_width,
                            self.text_height,
                        ),
                        self.scale,
                        parent_alpha,
                    );
                }
            }
        }
        let color = if self.disabled {
            self.style
                .disabled_font_color
                .unwrap_or(self.style.font_color)
        } else if self.focused {
            self.style
                .focused_font_color
                .unwrap_or(self.style.font_color)
        } else {
            self.style.font_color
        };
        list.color = Color {
            a: color.a * parent_alpha,
            ..color
        };
        if self.display_text.is_empty() {
            if !self.focused {
                if let Some(message) = &self.message_text {
                    list.color = Color {
                        a: self.style.message_font_color.a * parent_alpha,
                        ..self.style.message_font_color
                    };
                    list.text(
                        message,
                        [x, y],
                        self.scale,
                        0.0,
                        self.alignment | align::TOP,
                        self.style.message_font.unwrap_or(self.style.font),
                    );
                }
            }
        } else if let Some(area) = &self.area {
            for (line, &(start, end)) in area
                .lines
                .iter()
                .enumerate()
                .skip(area.first_line)
                .take(area.lines_showing)
            {
                let text = render_text(&self.display_text[start..end]);
                list.text(
                    &text,
                    [
                        x,
                        y - (line - area.first_line) as f32 * self.layout.line_height,
                    ],
                    self.scale,
                    0.0,
                    align::LEFT | align::TOP,
                    self.style.font,
                );
            }
        } else {
            let text = render_text(&self.display_text[self.visible_start..self.visible_end]);
            list.text(
                &text,
                [x + self.text_offset, y],
                self.scale,
                0.0,
                align::LEFT | align::TOP,
                self.style.font,
            );
        }
        if self.cursor_visible() {
            if let Some(cursor) = &self.style.cursor {
                let bounds = if let Some(area) = &self.area {
                    let offset = area.lines.get(area.cursor_line).map_or(0.0, |&(start, _)| {
                        self.layout.positions[self.cursor] - self.layout.positions[start]
                    });
                    Bounds::new(
                        x + offset + self.layout.font_offset + self.layout.cursor_x,
                        y - self.layout.descent / 2.0
                            - (area.cursor_line - area.first_line + 1) as f32
                                * self.layout.line_height,
                        self.style.cursor_width,
                        self.layout.line_height,
                    )
                } else {
                    Bounds::new(
                        x + self.text_offset + self.layout.positions[self.cursor]
                            - self.layout.positions[self.visible_start]
                            + self.layout.font_offset
                            + self.layout.cursor_x,
                        y - self.text_height - self.layout.descent,
                        self.style.cursor_width,
                        self.text_height,
                    )
                };
                cursor.draw(list, bounds, self.scale, parent_alpha);
            }
        }
        list.pop_clip();
        list.text_markup = old_markup;
    }
}

fn render_text(text: &[u16]) -> String {
    text.iter()
        .map(|&unit| {
            // FontData.getGlyph(char) draws each surrogate through missingGlyph.
            // NUL names that exact glyph in the native face, without changing stored text.
            if (0xd800..=0xdfff).contains(&unit) {
                '\0'
            } else {
                char::from_u32(unit as u32).unwrap()
            }
        })
        .collect()
}

fn java_digit(c: u16) -> bool {
    // Character.isDigit is Unicode General_Category=Nd, not Rust's broader is_numeric.
    const STARTS: &[u16] = &[
        0x30, 0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66,
        0xde6, 0xe50, 0xed0, 0xf20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90,
        0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0,
        0xff10,
    ];
    STARTS.iter().any(|&start| c >= start && c < start + 10)
}
pub(super) fn java_word(c: u16) -> bool {
    JAVA_LETTER_RANGES
        .binary_search_by(|&(start, end)| {
            if end < c {
                std::cmp::Ordering::Less
            } else if start > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
        || java_digit(c)
}

// Java 17 Character.isLetter(char): Unicode 13 BMP Lu/Ll/Lt/Lm/Lo.
// Rust is_alphabetic also accepts Other_Alphabetic marks, which Arc does not.
const JAVA_LETTER_RANGES: &[(u16, u16)] = &[
    (0x0041, 0x005a),
    (0x0061, 0x007a),
    (0x00aa, 0x00aa),
    (0x00b5, 0x00b5),
    (0x00ba, 0x00ba),
    (0x00c0, 0x00d6),
    (0x00d8, 0x00f6),
    (0x00f8, 0x02c1),
    (0x02c6, 0x02d1),
    (0x02e0, 0x02e4),
    (0x02ec, 0x02ec),
    (0x02ee, 0x02ee),
    (0x0370, 0x0374),
    (0x0376, 0x0377),
    (0x037a, 0x037d),
    (0x037f, 0x037f),
    (0x0386, 0x0386),
    (0x0388, 0x038a),
    (0x038c, 0x038c),
    (0x038e, 0x03a1),
    (0x03a3, 0x03f5),
    (0x03f7, 0x0481),
    (0x048a, 0x052f),
    (0x0531, 0x0556),
    (0x0559, 0x0559),
    (0x0560, 0x0588),
    (0x05d0, 0x05ea),
    (0x05ef, 0x05f2),
    (0x0620, 0x064a),
    (0x066e, 0x066f),
    (0x0671, 0x06d3),
    (0x06d5, 0x06d5),
    (0x06e5, 0x06e6),
    (0x06ee, 0x06ef),
    (0x06fa, 0x06fc),
    (0x06ff, 0x06ff),
    (0x0710, 0x0710),
    (0x0712, 0x072f),
    (0x074d, 0x07a5),
    (0x07b1, 0x07b1),
    (0x07ca, 0x07ea),
    (0x07f4, 0x07f5),
    (0x07fa, 0x07fa),
    (0x0800, 0x0815),
    (0x081a, 0x081a),
    (0x0824, 0x0824),
    (0x0828, 0x0828),
    (0x0840, 0x0858),
    (0x0860, 0x086a),
    (0x08a0, 0x08b4),
    (0x08b6, 0x08c7),
    (0x0904, 0x0939),
    (0x093d, 0x093d),
    (0x0950, 0x0950),
    (0x0958, 0x0961),
    (0x0971, 0x0980),
    (0x0985, 0x098c),
    (0x098f, 0x0990),
    (0x0993, 0x09a8),
    (0x09aa, 0x09b0),
    (0x09b2, 0x09b2),
    (0x09b6, 0x09b9),
    (0x09bd, 0x09bd),
    (0x09ce, 0x09ce),
    (0x09dc, 0x09dd),
    (0x09df, 0x09e1),
    (0x09f0, 0x09f1),
    (0x09fc, 0x09fc),
    (0x0a05, 0x0a0a),
    (0x0a0f, 0x0a10),
    (0x0a13, 0x0a28),
    (0x0a2a, 0x0a30),
    (0x0a32, 0x0a33),
    (0x0a35, 0x0a36),
    (0x0a38, 0x0a39),
    (0x0a59, 0x0a5c),
    (0x0a5e, 0x0a5e),
    (0x0a72, 0x0a74),
    (0x0a85, 0x0a8d),
    (0x0a8f, 0x0a91),
    (0x0a93, 0x0aa8),
    (0x0aaa, 0x0ab0),
    (0x0ab2, 0x0ab3),
    (0x0ab5, 0x0ab9),
    (0x0abd, 0x0abd),
    (0x0ad0, 0x0ad0),
    (0x0ae0, 0x0ae1),
    (0x0af9, 0x0af9),
    (0x0b05, 0x0b0c),
    (0x0b0f, 0x0b10),
    (0x0b13, 0x0b28),
    (0x0b2a, 0x0b30),
    (0x0b32, 0x0b33),
    (0x0b35, 0x0b39),
    (0x0b3d, 0x0b3d),
    (0x0b5c, 0x0b5d),
    (0x0b5f, 0x0b61),
    (0x0b71, 0x0b71),
    (0x0b83, 0x0b83),
    (0x0b85, 0x0b8a),
    (0x0b8e, 0x0b90),
    (0x0b92, 0x0b95),
    (0x0b99, 0x0b9a),
    (0x0b9c, 0x0b9c),
    (0x0b9e, 0x0b9f),
    (0x0ba3, 0x0ba4),
    (0x0ba8, 0x0baa),
    (0x0bae, 0x0bb9),
    (0x0bd0, 0x0bd0),
    (0x0c05, 0x0c0c),
    (0x0c0e, 0x0c10),
    (0x0c12, 0x0c28),
    (0x0c2a, 0x0c39),
    (0x0c3d, 0x0c3d),
    (0x0c58, 0x0c5a),
    (0x0c60, 0x0c61),
    (0x0c80, 0x0c80),
    (0x0c85, 0x0c8c),
    (0x0c8e, 0x0c90),
    (0x0c92, 0x0ca8),
    (0x0caa, 0x0cb3),
    (0x0cb5, 0x0cb9),
    (0x0cbd, 0x0cbd),
    (0x0cde, 0x0cde),
    (0x0ce0, 0x0ce1),
    (0x0cf1, 0x0cf2),
    (0x0d04, 0x0d0c),
    (0x0d0e, 0x0d10),
    (0x0d12, 0x0d3a),
    (0x0d3d, 0x0d3d),
    (0x0d4e, 0x0d4e),
    (0x0d54, 0x0d56),
    (0x0d5f, 0x0d61),
    (0x0d7a, 0x0d7f),
    (0x0d85, 0x0d96),
    (0x0d9a, 0x0db1),
    (0x0db3, 0x0dbb),
    (0x0dbd, 0x0dbd),
    (0x0dc0, 0x0dc6),
    (0x0e01, 0x0e30),
    (0x0e32, 0x0e33),
    (0x0e40, 0x0e46),
    (0x0e81, 0x0e82),
    (0x0e84, 0x0e84),
    (0x0e86, 0x0e8a),
    (0x0e8c, 0x0ea3),
    (0x0ea5, 0x0ea5),
    (0x0ea7, 0x0eb0),
    (0x0eb2, 0x0eb3),
    (0x0ebd, 0x0ebd),
    (0x0ec0, 0x0ec4),
    (0x0ec6, 0x0ec6),
    (0x0edc, 0x0edf),
    (0x0f00, 0x0f00),
    (0x0f40, 0x0f47),
    (0x0f49, 0x0f6c),
    (0x0f88, 0x0f8c),
    (0x1000, 0x102a),
    (0x103f, 0x103f),
    (0x1050, 0x1055),
    (0x105a, 0x105d),
    (0x1061, 0x1061),
    (0x1065, 0x1066),
    (0x106e, 0x1070),
    (0x1075, 0x1081),
    (0x108e, 0x108e),
    (0x10a0, 0x10c5),
    (0x10c7, 0x10c7),
    (0x10cd, 0x10cd),
    (0x10d0, 0x10fa),
    (0x10fc, 0x1248),
    (0x124a, 0x124d),
    (0x1250, 0x1256),
    (0x1258, 0x1258),
    (0x125a, 0x125d),
    (0x1260, 0x1288),
    (0x128a, 0x128d),
    (0x1290, 0x12b0),
    (0x12b2, 0x12b5),
    (0x12b8, 0x12be),
    (0x12c0, 0x12c0),
    (0x12c2, 0x12c5),
    (0x12c8, 0x12d6),
    (0x12d8, 0x1310),
    (0x1312, 0x1315),
    (0x1318, 0x135a),
    (0x1380, 0x138f),
    (0x13a0, 0x13f5),
    (0x13f8, 0x13fd),
    (0x1401, 0x166c),
    (0x166f, 0x167f),
    (0x1681, 0x169a),
    (0x16a0, 0x16ea),
    (0x16f1, 0x16f8),
    (0x1700, 0x170c),
    (0x170e, 0x1711),
    (0x1720, 0x1731),
    (0x1740, 0x1751),
    (0x1760, 0x176c),
    (0x176e, 0x1770),
    (0x1780, 0x17b3),
    (0x17d7, 0x17d7),
    (0x17dc, 0x17dc),
    (0x1820, 0x1878),
    (0x1880, 0x1884),
    (0x1887, 0x18a8),
    (0x18aa, 0x18aa),
    (0x18b0, 0x18f5),
    (0x1900, 0x191e),
    (0x1950, 0x196d),
    (0x1970, 0x1974),
    (0x1980, 0x19ab),
    (0x19b0, 0x19c9),
    (0x1a00, 0x1a16),
    (0x1a20, 0x1a54),
    (0x1aa7, 0x1aa7),
    (0x1b05, 0x1b33),
    (0x1b45, 0x1b4b),
    (0x1b83, 0x1ba0),
    (0x1bae, 0x1baf),
    (0x1bba, 0x1be5),
    (0x1c00, 0x1c23),
    (0x1c4d, 0x1c4f),
    (0x1c5a, 0x1c7d),
    (0x1c80, 0x1c88),
    (0x1c90, 0x1cba),
    (0x1cbd, 0x1cbf),
    (0x1ce9, 0x1cec),
    (0x1cee, 0x1cf3),
    (0x1cf5, 0x1cf6),
    (0x1cfa, 0x1cfa),
    (0x1d00, 0x1dbf),
    (0x1e00, 0x1f15),
    (0x1f18, 0x1f1d),
    (0x1f20, 0x1f45),
    (0x1f48, 0x1f4d),
    (0x1f50, 0x1f57),
    (0x1f59, 0x1f59),
    (0x1f5b, 0x1f5b),
    (0x1f5d, 0x1f5d),
    (0x1f5f, 0x1f7d),
    (0x1f80, 0x1fb4),
    (0x1fb6, 0x1fbc),
    (0x1fbe, 0x1fbe),
    (0x1fc2, 0x1fc4),
    (0x1fc6, 0x1fcc),
    (0x1fd0, 0x1fd3),
    (0x1fd6, 0x1fdb),
    (0x1fe0, 0x1fec),
    (0x1ff2, 0x1ff4),
    (0x1ff6, 0x1ffc),
    (0x2071, 0x2071),
    (0x207f, 0x207f),
    (0x2090, 0x209c),
    (0x2102, 0x2102),
    (0x2107, 0x2107),
    (0x210a, 0x2113),
    (0x2115, 0x2115),
    (0x2119, 0x211d),
    (0x2124, 0x2124),
    (0x2126, 0x2126),
    (0x2128, 0x2128),
    (0x212a, 0x212d),
    (0x212f, 0x2139),
    (0x213c, 0x213f),
    (0x2145, 0x2149),
    (0x214e, 0x214e),
    (0x2183, 0x2184),
    (0x2c00, 0x2c2e),
    (0x2c30, 0x2c5e),
    (0x2c60, 0x2ce4),
    (0x2ceb, 0x2cee),
    (0x2cf2, 0x2cf3),
    (0x2d00, 0x2d25),
    (0x2d27, 0x2d27),
    (0x2d2d, 0x2d2d),
    (0x2d30, 0x2d67),
    (0x2d6f, 0x2d6f),
    (0x2d80, 0x2d96),
    (0x2da0, 0x2da6),
    (0x2da8, 0x2dae),
    (0x2db0, 0x2db6),
    (0x2db8, 0x2dbe),
    (0x2dc0, 0x2dc6),
    (0x2dc8, 0x2dce),
    (0x2dd0, 0x2dd6),
    (0x2dd8, 0x2dde),
    (0x2e2f, 0x2e2f),
    (0x3005, 0x3006),
    (0x3031, 0x3035),
    (0x303b, 0x303c),
    (0x3041, 0x3096),
    (0x309d, 0x309f),
    (0x30a1, 0x30fa),
    (0x30fc, 0x30ff),
    (0x3105, 0x312f),
    (0x3131, 0x318e),
    (0x31a0, 0x31bf),
    (0x31f0, 0x31ff),
    (0x3400, 0x4dbf),
    (0x4e00, 0x9ffc),
    (0xa000, 0xa48c),
    (0xa4d0, 0xa4fd),
    (0xa500, 0xa60c),
    (0xa610, 0xa61f),
    (0xa62a, 0xa62b),
    (0xa640, 0xa66e),
    (0xa67f, 0xa69d),
    (0xa6a0, 0xa6e5),
    (0xa717, 0xa71f),
    (0xa722, 0xa788),
    (0xa78b, 0xa7bf),
    (0xa7c2, 0xa7ca),
    (0xa7f5, 0xa801),
    (0xa803, 0xa805),
    (0xa807, 0xa80a),
    (0xa80c, 0xa822),
    (0xa840, 0xa873),
    (0xa882, 0xa8b3),
    (0xa8f2, 0xa8f7),
    (0xa8fb, 0xa8fb),
    (0xa8fd, 0xa8fe),
    (0xa90a, 0xa925),
    (0xa930, 0xa946),
    (0xa960, 0xa97c),
    (0xa984, 0xa9b2),
    (0xa9cf, 0xa9cf),
    (0xa9e0, 0xa9e4),
    (0xa9e6, 0xa9ef),
    (0xa9fa, 0xa9fe),
    (0xaa00, 0xaa28),
    (0xaa40, 0xaa42),
    (0xaa44, 0xaa4b),
    (0xaa60, 0xaa76),
    (0xaa7a, 0xaa7a),
    (0xaa7e, 0xaaaf),
    (0xaab1, 0xaab1),
    (0xaab5, 0xaab6),
    (0xaab9, 0xaabd),
    (0xaac0, 0xaac0),
    (0xaac2, 0xaac2),
    (0xaadb, 0xaadd),
    (0xaae0, 0xaaea),
    (0xaaf2, 0xaaf4),
    (0xab01, 0xab06),
    (0xab09, 0xab0e),
    (0xab11, 0xab16),
    (0xab20, 0xab26),
    (0xab28, 0xab2e),
    (0xab30, 0xab5a),
    (0xab5c, 0xab69),
    (0xab70, 0xabe2),
    (0xac00, 0xd7a3),
    (0xd7b0, 0xd7c6),
    (0xd7cb, 0xd7fb),
    (0xf900, 0xfa6d),
    (0xfa70, 0xfad9),
    (0xfb00, 0xfb06),
    (0xfb13, 0xfb17),
    (0xfb1d, 0xfb1d),
    (0xfb1f, 0xfb28),
    (0xfb2a, 0xfb36),
    (0xfb38, 0xfb3c),
    (0xfb3e, 0xfb3e),
    (0xfb40, 0xfb41),
    (0xfb43, 0xfb44),
    (0xfb46, 0xfbb1),
    (0xfbd3, 0xfd3d),
    (0xfd50, 0xfd8f),
    (0xfd92, 0xfdc7),
    (0xfdf0, 0xfdfb),
    (0xfe70, 0xfe74),
    (0xfe76, 0xfefc),
    (0xff21, 0xff3a),
    (0xff41, 0xff5a),
    (0xff66, 0xffbe),
    (0xffc2, 0xffc7),
    (0xffca, 0xffcf),
    (0xffd2, 0xffd7),
    (0xffda, 0xffdc),
];
