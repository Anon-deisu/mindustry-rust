// Source: core/src/mindustry/editor/MapInfoDialog.java
use crate::{
    arc::scene::ui::{
        text_area::TextArea,
        text_field::{
            TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldStyle, next_focus,
        },
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::{network_widgets::DialogFrame, settings_menu_dialog::SettingsScroll},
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
    pressed: Option<Hit>,
    scroll: SettingsScroll,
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
            pressed: None,
            scroll: SettingsScroll::default(),
            label_width: 150.0,
            button_padding: [0.0; 4],
        }
    }
}
impl MapInfoDialog {
    pub(crate) fn act_scroll(&mut self, delta: f32) {
        self.scroll.act(delta);
    }

    pub fn show(
        &mut self,
        tags: &mut HashMap<String, String>,
        metrics: &impl TextMetrics,
        mobile: bool,
    ) -> io::Result<()> {
        // Table.field/area installs its initial text before Cell.maxTextLength.
        // Existing long metadata is not truncated by merely opening Map Info.
        self.name = TextField::new(tags.get("name").map_or("", String::as_str), metrics);
        self.name.max_length = 50;
        self.description =
            TextArea::new(tags.get("description").map_or("", String::as_str), metrics);
        self.description.max_length = 1000;
        self.author = TextField::new(tags.get("author").map_or("", String::as_str), metrics);
        self.author.max_length = 50;
        // setup's name.change(), description.change(), author.change().
        for field in Field::ALL {
            self.field_mut(field).mobile = mobile;
            tags.insert(
                field.key().into(),
                self.field(field).text().map_err(io::Error::other)?,
            );
        }
        self.shown = true;
        self.focused = None;
        self.pressed = None;
        self.scroll = SettingsScroll::default();
        Ok(())
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.focus(None);
        self.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.scroll.resize(self.pane(), self.content_height());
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
    fn content_center(&self) -> f32 {
        let pane = self.pane();
        pane.x + SettingsScroll::content_width(pane, self.content_height(), self.frame.scale) / 2.0
    }
    fn button_group(&self) -> Bounds {
        let s = self.frame.scale;
        let [left, right, top, bottom] = self.button_padding;
        let width = (460.0 + left + right) * s;
        Bounds::new(
            self.content_center() - width / 2.0,
            self.content_top() - (566.0 + top + bottom) * s,
            width,
            (240.0 + top + bottom) * s,
        )
    }
    fn content_top(&self) -> f32 {
        let pane = self.pane();
        let height = self.content_height();
        pane.y + pane.height - (pane.height - height).max(0.0) / 2.0
            + self.scroll.offset(pane, height)
    }
    fn field_bounds(&self, field: Field) -> Bounds {
        let s = self.frame.scale;
        let width = (self.label_width + 400.0) * s;
        let x = self.content_center() - width / 2.0 + self.label_width * s;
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
        let height = self.content_height();
        let s = self.frame.scale;
        if let UiInput::PointerMoved { x, y } = &event {
            let previous = self.frame.pointer;
            self.frame.pointer = [*x, *y];
            if self
                .scroll
                .drag(previous, self.frame.pointer, pane, height, s)
            {
                self.pressed = None;
                return Ok(out);
            }
            for field in Field::ALL {
                if self.focused != Some(field) {
                    self.field_mut(field).input(&event, metrics);
                }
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
            self.focus(next);
            if next.is_none() && self.scroll.press(self.frame.pointer, pane, height, s) {
                self.pressed = None;
                return Ok(out);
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
            UiInput::Scroll { amount }
                if pane.contains(self.frame.pointer[0], self.frame.pointer[1]) =>
            {
                self.scroll.wheel(amount, pane, height);
            }
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
                self.scroll.release();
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
                list.cursor_hit(bounds.rect(), crate::ui::fonts::Cursor::Hand);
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
        self.scroll
            .draw(list, styles, pane, self.content_height(), s);
        self.frame.pressed = None;
        list.reset();
    }
}
