// Source: core/src/mindustry/editor/MapInfoDialog.java
use crate::{
    arc::scene::ui::{
        scroll_pane::{DrawableMetrics, ScrollPane},
        text_area::TextArea,
        text_field::{
            TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldInput, TextFieldResponse,
            TextFieldStyle, next_focus,
        },
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        menu_builder::{MenuAssetSource, PaneGesture, pane_bounds},
    },
};
use std::{collections::HashMap, io, time::Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum MapInfoCommand {
    Rules,
    Waves,
    Objectives,
    Generation,
    Locales,
    Processors,
    Assets,
    Text(TextFieldCommand),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Name,
    Description,
    Author,
}
impl Field {
    const ALL: [Self; 3] = [Self::Name, Self::Description, Self::Author];
    fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Description => "description",
            Self::Author => "author",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Name => "@editor.mapname",
            Self::Description => "@editor.description",
            Self::Author => "@editor.author",
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Back,
    Rules,
    Waves,
    Objectives,
    Generation,
    Locales,
    Processors,
    Assets,
}

/// Native candidates temporarily own the selection in the editor's length-limited fields.
#[derive(Default)]
pub(crate) struct EditorFieldIme {
    selection: Option<(usize, usize)>,
}
impl EditorFieldIme {
    fn preview(
        &mut self,
        field: &mut TextField,
        event: &TextFieldInput,
        metrics: &impl TextMetrics,
    ) -> TextFieldResponse {
        if field.composition.is_none() && matches!(event, TextFieldInput::ImePreedit { .. }) {
            self.selection = field.has_selection()
                .then(|| (field.selection_start(), field.cursor_position()));
        }
        // Arc's IME uses setText for preview and restoration. Keep the suffix
        // and restore the selection even if an empty preedit precedes commit.
        let limit = std::mem::take(&mut field.max_length);
        let response = field.text_input(event, metrics);
        field.max_length = limit;
        if field.composition.is_none() {
            if let Some((start, end)) = self.selection.take() {
                field.set_selection(start, end);
            }
        }
        response
    }

    pub(crate) fn cancel(&mut self, field: &mut TextField, metrics: &impl TextMetrics) {
        self.preview(field, &TextFieldInput::ImeCancel, metrics);
    }

    pub(crate) fn input(
        &mut self,
        field: &mut TextField,
        event: &UiInput,
        metrics: &impl TextMetrics,
    ) -> TextFieldResponse {
        match event {
            UiInput::TextField(ime @ (
                TextFieldInput::ImePreedit { .. }
                | TextFieldInput::ImeCancel
                | TextFieldInput::NativeFocusLost
            )) => return self.preview(field, ime, metrics),
            // Commit against the real buffer so an identical preview still fires ChangeEvent.
            UiInput::KeyEscape
            | UiInput::SelectAll
            | UiInput::Text(_)
            | UiInput::TextField(
                TextFieldInput::ImeCommit(_)
                | TextFieldInput::ClipboardPaste(_)
                | TextFieldInput::ClipboardPasteUtf16 { .. },
            ) if field.composition.is_some() => self.cancel(field, metrics),
            _ => {}
        }
        field.input(event, metrics)
    }
}

pub struct MapInfoDialog {
    pub shown: bool,
    frame: DialogFrame,
    name: TextField,
    description: TextArea,
    author: TextField,
    focused: Option<Field>,
    ime: EditorFieldIme,
    pressed: Option<Hit>,
    scroll: ScrollPane,
    gesture: Option<PaneGesture>,
    window_padding: [f32; 4],
    title_height: f32,
    label_width: f32,
    button_padding: [f32; 4],
}
impl Default for MapInfoDialog {
    fn default() -> Self {
        Self {
            shown: false,
            frame: DialogFrame::default(),
            name: TextField::default(),
            description: TextArea::default(),
            author: TextField::default(),
            focused: None,
            ime: EditorFieldIme::default(),
            pressed: None,
            scroll: ScrollPane::default(),
            gesture: None,
            window_padding: [0.0; 4],
            title_height: 0.0,
            label_width: 150.0,
            button_padding: [0.0; 4],
        }
    }
}
impl MapInfoDialog {
    pub fn show(
        &mut self,
        tags: &mut HashMap<String, String>,
        metrics: &impl TextMetrics,
    ) -> io::Result<()> {
        self.name = TextField::default();
        self.description = TextArea::default();
        self.author = TextField::default();
        // Table.field/area loads text before Cell.maxTextLength. The three
        // change() calls then write the field values, including newline filtering.
        for field in Field::ALL {
            let input = self.field_mut(field);
            let tag = tags.entry(field.key().into()).or_default();
            input.set_text(tag, metrics);
            input.max_length = if field == Field::Description { 1000 } else { 50 };
            *tag = input.text().map_err(io::Error::other)?;
        }
        self.shown = true;
        self.focused = None;
        self.ime = EditorFieldIme::default();
        self.pressed = None;
        self.gesture = None;
        self.scroll = ScrollPane {
            disable: [true, false],
            ..ScrollPane::default()
        };
        self.title_height = metrics.line_height(FontKind::Default, 1.0);
        self.layout_scroll();
        Ok(())
    }
    pub fn sync_pointer(&mut self, [x, y]: [f32; 2], metrics: &impl TextMetrics) {
        self.frame.pointer = [x, y];
        for field in Field::ALL {
            self.field_mut(field).input(&UiInput::PointerMoved { x, y }, metrics);
        }
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.focus(None);
        self.pressed = None;
        self.gesture = None;
        self.scroll.cancel();
    }
    pub fn update(&mut self, delta_seconds: f32) {
        self.scroll.act(delta_seconds);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.layout_scroll();
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown {
            return None;
        }
        self.focused
            .filter(|field| self.field(*field).focused())
            .map(|field| self.field(field).instance_id())
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.name.cancel_native_repeat(id);
        self.description.cancel_native_repeat(id);
        self.author.cancel_native_repeat(id);
    }
    fn field(&self, field: Field) -> &TextField {
        match field {
            Field::Name => &self.name,
            Field::Description => &self.description,
            Field::Author => &self.author,
        }
    }
    fn field_mut(&mut self, field: Field) -> &mut TextField {
        self.editor(field).0
    }
    fn editor(&mut self, field: Field) -> (&mut TextField, &mut EditorFieldIme) {
        let input: &mut TextField = match field {
            Field::Name => &mut self.name,
            Field::Description => &mut self.description,
            Field::Author => &mut self.author,
        };
        (input, &mut self.ime)
    }
    fn focus(&mut self, next: Option<Field>) {
        if let Some(previous) = self.focused.take() {
            self.field_mut(previous).set_focused(false);
        }
        if let Some(next) = next {
            self.field_mut(next).set_focused(true);
        }
        self.focused = next;
    }
    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        let [left, right, top, bottom] = self.window_padding;
        // Dialog pads cont and its pane by 3, with a padded 64-high close button.
        let available = self.frame.height
            - (top + bottom + self.title_height + 11.0 + 12.0 + 76.0) * s;
        let height = available.max(0.0).min(self.content_height());
        Bounds::new(
            (left + 6.0) * s,
            (bottom + 82.0) * s + (available - height) / 2.0,
            self.frame.width - (left + right + 12.0) * s,
            height,
        )
    }
    fn viewport(&self) -> Bounds {
        pane_bounds(self.pane(), self.scroll.widget_area)
    }
    fn layout_scroll(&mut self) {
        let pane = self.pane();
        self.scroll.layout(pane.width, pane.height, [pane.width, self.content_height()]);
        self.scroll.prepare_draw();
    }
    fn content_center_x(&self) -> f32 {
        let viewport = self.viewport();
        viewport.x + viewport.width / 2.0
    }
    fn content_height(&self) -> f32 {
        (582.0 + self.button_padding[2] + self.button_padding[3]) * self.frame.scale
    }
    fn button_group(&self) -> Bounds {
        let s = self.frame.scale;
        let [left, right, top, bottom] = self.button_padding;
        let width = (460.0 + left + right) * s;
        Bounds::new(
            self.content_center_x() - width / 2.0,
            self.content_top() - (566.0 + top + bottom) * s,
            width,
            (240.0 + top + bottom) * s,
        )
    }
    fn content_top(&self) -> f32 {
        self.pane().y + self.scroll.widget_position()[1] + self.scroll.widget_size[1]
    }
    fn field_bounds(&self, field: Field) -> Bounds {
        let s = self.frame.scale;
        let width = (self.label_width + 400.0) * s;
        let x = self.content_center_x() - width / 2.0 + self.label_width * s;
        let (below, height) = match field {
            Field::Name => (86.0, 55.0),
            Field::Description => (241.0, 140.0),
            Field::Author => (311.0, 55.0),
        };
        Bounds::new(x, self.content_top() - below * s, 400.0 * s, height * s)
    }
    fn buttons(&self) -> Vec<(Hit, Bounds, &'static str, &'static str)> {
        let s = self.frame.scale;
        let [left, right, _, bottom] = self.window_padding;
        let close = Bounds::new(
            (self.frame.width + (left - right - 210.0) * s) / 2.0,
            (bottom + 6.0) * s, 210.0 * s, 64.0 * s,
        );
        let mut buttons = vec![(Hit::Back, close, "@back", "left")];
        for (index, (hit, label, icon)) in [
            (Hit::Rules, "@editor.rules", "list"),
            (Hit::Waves, "@editor.waves", "units"),
            (Hit::Objectives, "@editor.objectives", "info"),
            (Hit::Generation, "@editor.generation", "terrain"),
            (Hit::Locales, "@editor.locales", "fileText"),
            (Hit::Processors, "@editor.worldprocessors", "logic"),
            (Hit::Assets, "@asset.title", "fileCode"),
        ]
        .into_iter()
        .enumerate()
        {
            buttons.push((
                hit,
                Bounds::new(
                    self.button_group().x
                        + self.button_padding[0] * s
                        + (index % 2) as f32 * 230.0 * s,
                    self.content_top()
                        - (386.0 + self.button_padding[2] + (index / 2) as f32 * 60.0) * s,
                    if index == 6 { 460.0 * s } else { 230.0 * s },
                    60.0 * s,
                ),
                label,
                icon,
            ));
        }
        buttons
    }
    fn hit(&self) -> Option<Hit> {
        self.buttons()
            .into_iter()
            .find(|(hit, bounds, _, _)| {
                bounds.contains(self.frame.pointer[0], self.frame.pointer[1])
                    && (*hit == Hit::Back
                        || self
                            .viewport()
                            .contains(self.frame.pointer[0], self.frame.pointer[1]))
            })
            .map(|(hit, _, _, _)| hit)
    }
    fn traverse(&mut self, current: Field, backwards: bool, out: &mut Vec<MapInfoCommand>) {
        let bounds = self.field_bounds(current);
        let targets: Vec<_> = Field::ALL
            .into_iter()
            .map(|field| {
                let b = self.field_bounds(field);
                let f = self.field(field);
                TextFieldFocusTarget {
                    id: field,
                    position: [b.x, b.y],
                    visible: self.shown,
                    disabled: f.disabled,
                    focus_traversal: f.focus_traversal,
                }
            })
            .collect();
        let next = next_focus(current, [bounds.x, bounds.y], &targets, backwards);
        self.focus(next);
        if next.is_none() {
            out.push(MapInfoCommand::Text(TextFieldCommand::OnscreenKeyboard(
                false,
            )));
        }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        tags: &mut HashMap<String, String>,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<MapInfoCommand>> {
        let mut out = Vec::new();
        for field in Field::ALL {
            let bounds = self.field_bounds(field);
            self.field_mut(field).set_bounds(bounds, metrics);
        }
        let pane = self.pane();
        if let UiInput::PointerMoved { x, y } = event {
            self.sync_pointer([x, y], metrics);
            if let Some(gesture) = &mut self.gesture {
                if let Some([dx, dy]) = gesture.dragged(
                    [x, y], 0, Instant::now(), self.scroll.half_tap_square_size,
                ) {
                    self.scroll.panning = true;
                    if self.scroll.pan(dx, dy) {
                        self.pressed = None;
                    }
                }
            } else {
                self.scroll.pointer_dragged(x - pane.x, y - pane.y, 0);
            }
            return Ok(out);
        }
        if matches!(event, UiInput::PointerDown) {
            let [x, y] = self.frame.pointer;
            let next = Field::ALL.into_iter().find(|field| {
                self.viewport().contains(x, y) && self.field_bounds(*field).contains(x, y)
            });
            if self.focused != next {
                if let Some(previous) = self.focused {
                    let (input, ime) = self.editor(previous);
                    ime.cancel(input, metrics);
                }
                self.focus(next);
            }
            self.pressed = self.hit();
            if pane.contains(x, y) {
                if self.scroll.pointer_down(x - pane.x, y - pane.y, 0, true) {
                    self.pressed = None;
                } else if self.scroll.scroll[1] && next.is_none() {
                    // Text fields retain drag focus for selecting text.
                    self.scroll.gesture_touch_down();
                    self.gesture = Some(PaneGesture::new(0, [x, y], 0, Instant::now()));
                }
            }
        }
        if let Some(field) = self.focused {
            let (input, ime) = self.editor(field);
            let response = ime.input(input, &event, metrics);
            if response.changed {
                tags.insert(field.key().into(), input.text().map_err(io::Error::other)?);
            }
            for command in response.commands {
                match command {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { backwards } => {
                        self.traverse(field, backwards, &mut out)
                    }
                    command => out.push(MapInfoCommand::Text(command)),
                }
            }
        }
        match event {
            UiInput::KeyEscape => self.hide(),
            UiInput::Scroll { amount } => {
                self.scroll.wheel(0.0, amount);
            }
            UiInput::PointerUp => {
                self.scroll.pointer_up(0);
                if let Some(mut gesture) = self.gesture.take() {
                    if gesture.up(self.frame.pointer, 0, Instant::now(), &mut self.scroll) {
                        self.pressed = None;
                    }
                }
                let hit = self.hit();
                if self.pressed.take() == hit {
                    if let Some(hit) = hit {
                        match hit {
                            Hit::Back => self.hide(),
                            // These five source callbacks open the child before hiding this dialog.
                            Hit::Rules => out.push(MapInfoCommand::Rules),
                            Hit::Waves => out.push(MapInfoCommand::Waves),
                            Hit::Objectives => out.push(MapInfoCommand::Objectives),
                            Hit::Generation => out.push(MapInfoCommand::Generation),
                            Hit::Locales => out.push(MapInfoCommand::Locales),
                            // The source explicitly reverses that order for processors/assets.
                            Hit::Processors => {
                                self.hide();
                                out.push(MapInfoCommand::Processors);
                            }
                            Hit::Assets => {
                                self.hide();
                                out.push(MapInfoCommand::Assets);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(out)
    }
    pub fn layout(
        &mut self,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let s = self.frame.scale;
        self.window_padding = assets.drawable_padding("window-empty");
        self.button_padding = assets.drawable_padding("button");
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * s,
                min_height: region.height * s,
                ..Default::default()
            }
        };
        self.scroll.style.v_scroll = Some(metric("scroll"));
        self.scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
        self.layout_scroll();
        self.label_width = Field::ALL
            .into_iter()
            .map(|field| metrics.width(bundle.resolve(field.label()), FontKind::Default, 1.0))
            .fold(0.0, f32::max)
            + 8.0;
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        self.layout(bundle, metrics, assets);
        let s = self.frame.scale;
        self.frame
            .background(list, bundle, styles, "@editor.mapinfo");
        let viewport = self.viewport();
        list.push_clip(viewport.rect());
        crate::ui::styles::Drawable::Atlas("button").draw(list, self.button_group(), s, 1.0);
        for field in Field::ALL {
            let bounds = self.field_bounds(field);
            list.color = WHITE;
            list.text(
                bundle.resolve(field.label()),
                [
                    bounds.x - self.label_width * s,
                    bounds.y + bounds.height / 2.0 + if field == Field::Name { 7.5 * s } else { 0.0 },
                ],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            let f = self.field_mut(field);
            f.scale = s;
            f.style = TextFieldStyle::from_style(
                styles.get(if field == Field::Description {
                    "areaField"
                } else {
                    "defaultField"
                }),
                assets,
                s,
            );
            f.message_text = if field == Field::Description {
                None
            } else {
                Some(bundle.resolve("@unknown").into())
            };
            f.set_bounds(bounds, metrics);
            f.prepare(metrics);
            f.draw(list, metrics, 1.0);
        }
        list.pop_clip();
        let hovered = self.hit();
        for (hit, bounds, label, icon) in self.buttons() {
            let close = hit == Hit::Back;
            if !close {
                list.push_clip(viewport.rect());
            }
            let state = if hovered == Some(hit) && self.pressed == Some(hit) {
                "down"
            } else if hovered == Some(hit) {
                "over"
            } else {
                "up"
            };
            styles.get(if close { "defaultt" } else { "flatt" })
                .drawable(state).unwrap().draw(list, bounds, s, 1.0);
            list.color = WHITE;
            let code = icon_code(icon).unwrap();
            let font = crate::ui::fonts::icon_font(icon);
            let size = assets.glyph_min_size(code, font);
            let left = bounds.x + (if close { self.button_padding[0] } else { 10.0 }) * s;
            let right = bounds.x + bounds.width - if close { self.button_padding[1] * s } else { 0.0 };
            let center_y = bounds.y + bounds.height / 2.0;
            list.glyph_drawable(code, font, [left, center_y - size / 2.0, size, size]);
            list.text_wrapped(
                bundle.resolve(label), [(left + size + right) / 2.0, center_y],
                right - left - size, s, align::CENTER, FontKind::Default,
            );
            if !close {
                list.pop_clip();
            }
        }
        if self.scroll.scroll[1] {
            let pane = self.pane();
            let style = styles.get("defaultPane");
            for (key, rect) in [
                ("vScroll", self.scroll.v_scroll_bounds),
                ("vScrollKnob", self.scroll.v_knob_bounds),
            ] {
                style.drawable(key).unwrap().draw(
                    list, pane_bounds(pane, rect), s, self.scroll.draw_alpha(),
                );
            }
        }
        list.reset();
    }
}
