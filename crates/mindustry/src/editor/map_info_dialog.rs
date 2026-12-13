// Source: core/src/mindustry/editor/MapInfoDialog.java
use crate::{
    arc::scene::ui::{
        text_area::TextArea,
        text_field::{
            TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldInput, TextFieldStyle,
            next_focus,
        },
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
    },
};
use std::{collections::HashMap, io};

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

pub struct MapInfoDialog {
    pub shown: bool,
    frame: DialogFrame,
    name: TextField,
    description: TextArea,
    author: TextField,
    focused: Option<Field>,
    selection_before_ime: Option<(usize, usize)>,
    pressed: Option<Hit>,
    scroll: f32,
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
            selection_before_ime: None,
            pressed: None,
            scroll: 0.0,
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
        // MapInfoDialog.setup creates missing keys. Keep imported metadata intact
        // across a visit, even when the current font cannot draw every character.
        for field in Field::ALL {
            let input = self.field_mut(field);
            input.only_font_chars = false;
            input.set_text(tags.entry(field.key().into()).or_default(), metrics);
            // Table.field/area loads the initial value before Cell.maxTextLength.
            input.max_length = if field == Field::Description { 1000 } else { 50 };
        }
        self.shown = true;
        self.focused = None;
        self.selection_before_ime = None;
        self.pressed = None;
        self.scroll = 0.0;
        Ok(())
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.focus(None);
        self.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.clamp_scroll();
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
        match field {
            Field::Name => &mut self.name,
            Field::Description => &mut self.description,
            Field::Author => &mut self.author,
        }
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
    fn update_preedit(
        &mut self,
        field: Field,
        event: &TextFieldInput,
        metrics: &impl TextMetrics,
    ) {
        // The candidate owns the temporary selection. Restore the original
        // range even when the host sends an empty preedit before ImeCommit.
        let input = self.field(field);
        if input.composition.is_none() && matches!(event, TextFieldInput::ImePreedit { .. }) {
            self.selection_before_ime = input
                .has_selection()
                .then(|| (input.selection_start(), input.cursor_position()));
        }
        // Arc's IME uses setText for both preview and restoration. Neither
        // operation should clip the original suffix or a long imported value.
        let input = self.field_mut(field);
        let limit = std::mem::take(&mut input.max_length);
        input.text_input(event, metrics);
        input.max_length = limit;
        if input.composition.is_none() {
            if let Some((start, end)) = self.selection_before_ime.take() {
                self.field_mut(field).set_selection(start, end);
            }
        }
    }
    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            16.0 * s,
            82.0 * s,
            self.frame.width - 32.0 * s,
            self.frame.height - 146.0 * s,
        )
    }
    fn content_height(&self) -> f32 {
        (582.0 + self.button_padding[2] + self.button_padding[3]) * self.frame.scale
    }
    fn button_group(&self) -> Bounds {
        let s = self.frame.scale;
        let [left, right, top, bottom] = self.button_padding;
        let width = (460.0 + left + right) * s;
        Bounds::new(
            (self.frame.width - width) / 2.0,
            self.content_top() - (566.0 + top + bottom) * s,
            width,
            (240.0 + top + bottom) * s,
        )
    }
    fn content_top(&self) -> f32 {
        let pane = self.pane();
        pane.y + pane.height - (pane.height - self.content_height()).max(0.0) / 2.0 + self.scroll
    }
    fn field_bounds(&self, field: Field) -> Bounds {
        let s = self.frame.scale;
        let width = (self.label_width + 400.0) * s;
        let x = (self.frame.width - width) / 2.0 + self.label_width * s;
        let (below, height) = match field {
            Field::Name => (86.0, 55.0),
            Field::Description => (241.0, 140.0),
            Field::Author => (311.0, 55.0),
        };
        Bounds::new(x, self.content_top() - below * s, 400.0 * s, height * s)
    }
    fn buttons(&self) -> Vec<(Hit, Bounds, &'static str, &'static str)> {
        let s = self.frame.scale;
        let mut buttons = vec![(Hit::Back, self.frame.footer(0, 1), "@back", "left")];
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
                            .pane()
                            .contains(self.frame.pointer[0], self.frame.pointer[1]))
            })
            .map(|(hit, _, _, _)| hit)
    }
    fn clamp_scroll(&mut self) {
        self.scroll = self
            .scroll
            .clamp(0.0, (self.content_height() - self.pane().height).max(0.0));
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
        if let Some(field) = self.focused {
            match &event {
                UiInput::TextField(
                    ime @ (TextFieldInput::ImePreedit { .. }
                    | TextFieldInput::ImeCancel
                    | TextFieldInput::NativeFocusLost),
                ) => {
                    self.update_preedit(field, ime, metrics);
                    return Ok(out);
                }
                // Restore the committed buffer before typing or leaving the field.
                // An identical candidate and commit must still fire ChangeEvent.
                UiInput::KeyEscape
                | UiInput::SelectAll
                | UiInput::Text(_)
                | UiInput::TextField(
                    TextFieldInput::ImeCommit(_)
                    | TextFieldInput::ClipboardPaste(_)
                    | TextFieldInput::ClipboardPasteUtf16 { .. },
                ) if self.field(field).composition.is_some() => {
                    self.update_preedit(field, &TextFieldInput::ImeCancel, metrics);
                }
                _ => {}
            }
        }
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
            for field in Field::ALL {
                self.field_mut(field).input(&event, metrics);
            }
        }
        if matches!(event, UiInput::PointerDown) {
            let next = Field::ALL.into_iter().find(|field| {
                self.field_bounds(*field)
                    .contains(self.frame.pointer[0], self.frame.pointer[1])
                    && self
                        .pane()
                        .contains(self.frame.pointer[0], self.frame.pointer[1])
            });
            if self.focused != next {
                if let Some(previous) = self.focused {
                    self.update_preedit(previous, &TextFieldInput::ImeCancel, metrics);
                }
                self.focus(next);
            }
        }
        if let Some(field) = self.focused {
            let response = self.field_mut(field).input(&event, metrics);
            if response.changed {
                tags.insert(
                    field.key().into(),
                    self.field(field).text().map_err(io::Error::other)?,
                );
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
                let height = self.pane().height;
                self.scroll += amount * height.min(height * 0.9 / 4.0);
                self.clamp_scroll();
            }
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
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
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let s = self.frame.scale;
        self.button_padding = assets.drawable_padding("button");
        self.clamp_scroll();
        self.label_width = Field::ALL
            .into_iter()
            .map(|field| metrics.width(bundle.resolve(field.label()), FontKind::Default, 1.0))
            .fold(0.0, f32::max)
            + 8.0;
        self.frame
            .background(list, bundle, styles, "@editor.mapinfo");
        let pane = self.pane();
        list.push_clip(pane.rect());
        crate::ui::styles::Drawable::Atlas("button").draw(list, self.button_group(), s, 1.0);
        for field in Field::ALL {
            let bounds = self.field_bounds(field);
            list.color = WHITE;
            list.text(
                bundle.resolve(field.label()),
                [
                    bounds.x - self.label_width * s,
                    bounds.y + bounds.height / 2.0,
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
        for (index, (hit, bounds, label, icon)) in self.buttons().into_iter().enumerate() {
            let close = hit == Hit::Back;
            if !close {
                list.push_clip(pane.rect());
            }
            self.frame.pressed = if self.pressed == Some(hit) {
                Some(index)
            } else {
                None
            };
            if close {
                self.frame
                    .button(list, bundle, styles, index, bounds, "", true);
            } else {
                let state = if self.pressed == Some(hit) {
                    "down"
                } else if bounds.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                    "over"
                } else {
                    "up"
                };
                styles
                    .get("flatt")
                    .drawable(state)
                    .unwrap()
                    .draw(list, bounds, s, 1.0);
            }
            list.color = WHITE;
            let text = bundle.resolve(label);
            let text_width = metrics.width(text, FontKind::Default, s);
            let center_x = bounds.x + bounds.width / 2.0;
            crate::ui::icon_draw::centered_font(
                list,
                icon_code(icon).unwrap(),
                crate::ui::fonts::icon_font(icon),
                [
                    center_x - text_width / 2.0 - 8.0 * s,
                    bounds.y + bounds.height / 2.0,
                ],
            );
            list.text(
                text,
                [center_x + 16.0 * s, bounds.y + bounds.height / 2.0],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            if !close {
                list.pop_clip();
            }
        }
        self.frame.pressed = None;
        list.reset();
    }
}
