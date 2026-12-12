// Source: core/src/mindustry/ui/dialogs/HostDialog.java
use super::network_widgets::DialogFrame;
use crate::{
    arc::{
        graphics::Color,
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldStyle},
        settings::Settings,
        util::strings::parse_int,
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{Bundle, Styles, UiInput, element::{Bounds, TextMetrics}, menu_builder::MenuAssetSource},
};
use std::{cell::Cell, rc::Rc};

const INFO_OK: usize = 7;

fn parse_port(text: &str) -> Option<i32> {
    let port = parse_int(text, i32::MIN);
    (1..=65535).contains(&port).then_some(port)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostCommand {
    Name(String),
    ChooseColor,
    Port(i32),
    FriendsOnly(bool),
    Host,
}

pub struct HostDialog {
    pub shown: bool,
    pub steam: bool,
    pub name: String,
    pub color: Color,
    pub port: String,
    pub friends_only: bool,
    pub hosting: bool,
    frame: DialogFrame,
    focused: usize,
    info: Option<&'static str>,
    field_change: Rc<Cell<Option<HostCommand>>>,
    name_editor: Option<TextField>,
    port_editor: Option<TextField>,
    name_source: String,
    port_source: String,
    field_style: TextFieldStyle,
    text_commands: Vec<TextFieldCommand>,
}
impl Default for HostDialog {
    fn default() -> Self {
        Self {
            shown: false,
            steam: false,
            name: String::new(),
            color: Color::WHITE,
            port: "6567".into(),
            friends_only: true,
            hosting: false,
            frame: DialogFrame::default(),
            focused: 0,
            info: None,
            field_change: Rc::new(Cell::new(None)),
            name_editor: None,
            port_editor: None,
            name_source: String::new(),
            port_source: String::new(),
            field_style: TextFieldStyle::default(),
            text_commands: Vec::new(),
        }
    }
}
impl HostDialog {
    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.field_style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.frame.scale);
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.hosting || self.info.is_some() { return None; }
        let editor = match self.focused {
            1 => self.name_editor.as_ref(),
            3 => self.port_editor.as_ref(),
            _ => None,
        };
        editor.filter(|editor| editor.focused()).map(TextField::instance_id)
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for editor in [&mut self.name_editor, &mut self.port_editor].into_iter().flatten() {
            editor.cancel_native_repeat(field_id);
        }
    }
    pub fn take_text_commands(&mut self) -> Vec<TextFieldCommand> {
        std::mem::take(&mut self.text_commands)
    }
    fn prepare_text(&mut self, metrics: &impl TextMetrics) {
        let name_bounds = self.rect(1);
        let port_bounds = self.rect(3);
        let active = self.shown && !self.hosting && self.info.is_none();
        for (id, value, source, slot, bounds, max_length) in [
            (1, &self.name, &mut self.name_source, &mut self.name_editor, name_bounds, 40),
            (3, &self.port, &mut self.port_source, &mut self.port_editor, port_bounds, 5),
        ] {
            if slot.is_none() {
                let mut editor = TextField::new(value, metrics);
                editor.max_length = max_length;
                editor.set_cursor_position(value.encode_utf16().count());
                if id == 3 {
                    editor.set_validator(Some(Rc::new(|text| {
                        parse_port(&String::from_utf16_lossy(text)).is_some()
                    })));
                }
                // Elem.newField publishes only valid changes. One native text event
                // can end in an invalid draft after changing the last valid port.
                let pending = Rc::clone(&self.field_change);
                editor.set_change_listener(Some(Rc::new(move |_, text| {
                    let text = String::from_utf16_lossy(text);
                    if id == 1 {
                        pending.set(Some(HostCommand::Name(text)));
                    } else if let Some(port) = parse_port(&text) {
                        pending.set(Some(HostCommand::Port(port)));
                    }
                    true
                })));
                *source = value.clone();
                *slot = Some(editor);
            }
            let editor = slot.as_mut().unwrap();
            // Public values can be updated by the application. Only those
            // external changes replace text; normal editing keeps the cursor
            // and an IME preedit is not overwritten by the committed value.
            if source.as_str() != value.as_str() {
                editor.set_text(value, metrics);
                *source = value.clone();
            }
            editor.style = self.field_style.clone();
            editor.scale = self.frame.scale;
            editor.disabled = self.hosting;
            editor.set_focused(active && id == self.focused);
            editor.set_bounds(bounds, metrics);
            editor.prepare(metrics);
            editor.input(&UiInput::PointerMoved { x: self.frame.pointer[0], y: self.frame.pointer[1] }, metrics);
        }
    }
    fn input_text(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> (bool, Vec<HostCommand>) {
        if !self.shown || self.hosting { return (false, Vec::new()); }
        let editor = match self.focused {
            1 => self.name_editor.as_mut().unwrap(),
            3 => self.port_editor.as_mut().unwrap(),
            _ => return (false, Vec::new()),
        };
        let response = editor.input(event, metrics);
        let commands = self.field_change.take().into_iter().collect();
        if response.changed {
            let text = editor.text().unwrap();
            if self.focused == 1 {
                self.name = text;
                self.name_source = self.name.clone();
            } else {
                self.port = text;
                self.port_source = self.port.clone();
            }
        }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {},
                TextFieldCommand::TraverseFocus { .. } => {
                    // With two fields forward and backward traversal coincide.
                    self.focused = if self.focused == 1 { 3 } else { 1 };
                }
                command => self.text_commands.push(command),
            }
        }
        (response.handled, commands)
    }
    pub fn load(&mut self, settings: &Settings) {
        self.name = settings.get_string("name").unwrap().into();
        self.port = settings.get_int_or("port", 6567).to_string();
        self.friends_only = !settings.get_bool_or("steampublichost2", false);
        self.name_editor = None;
        self.port_editor = None;
    }
    pub fn show(&mut self, settings: &mut Settings, color: Color) {
        self.shown = true;
        self.color = color;
        self.focused = 0;
        self.frame.pressed = None;
        if !self.steam {
            settings.run_once("hostinfo", || self.info = Some("@host.info"));
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    pub fn hosted(&mut self) {
        self.hosting = false;
        self.shown = false;
    }
    pub fn name_required(&mut self) {
        self.info = Some("@noname");
    }
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }
    fn rect(&self, id: usize) -> Bounds {
        let f = &self.frame;
        let p = f.center(440.0, if self.steam { 340.0 } else { 280.0 });
        let s = f.scale;
        match id {
            0 => f.footer(0, 1),
            1 => Bounds::new(
                p.x + 74.0 * s,
                p.y + p.height - 64.0 * s,
                p.width - 144.0 * s,
                54.0 * s,
            ),
            2 => Bounds::new(
                p.x + p.width - 64.0 * s,
                p.y + p.height - 64.0 * s,
                54.0 * s,
                54.0 * s,
            ),
            3 => Bounds::new(
                p.x + 74.0 * s,
                p.y + 98.0 * s,
                p.width - 144.0 * s,
                54.0 * s,
            ),
            4 => Bounds::new(
                p.x + 74.0 * s,
                p.y + 12.0 * s,
                p.width - 144.0 * s,
                70.0 * s,
            ),
            5 => Bounds::new(p.x + p.width - 64.0 * s, p.y + 12.0 * s, 60.0 * s, 70.0 * s),
            6 => Bounds::new(
                p.x + 74.0 * s,
                p.y + 176.0 * s,
                p.width - 144.0 * s,
                54.0 * s,
            ),
            _ => unreachable!(),
        }
    }
    fn hit(&self) -> Option<usize> {
        self.frame.hits((0..=6).map(|id| {
            (
                id,
                self.rect(id),
                !self.hosting
                    && match id {
                        4 => self.port_editor.as_ref().unwrap().is_valid(),
                        5 => !self.steam,
                        6 => self.steam,
                        _ => true,
                    },
            )
        }))
    }
    // UI.showInfo: the wrapped label determines the height of the dialog and
    // the position of its OK button, including for the multi-paragraph LAN help.
    fn info_layout(&self, text: &str, metrics: &impl TextMetrics) -> (Bounds, Bounds) {
        let f = &self.frame;
        let s = f.scale;
        let h = metrics.wrapped_height(text, FontKind::Default, s, 400.0 * s) + 88.0 * s;
        let panel = Bounds::new(f.width / 2.0 - 215.0 * s, (f.height - h) / 2.0, 430.0 * s, h);
        let ok = Bounds::new(f.width / 2.0 - 55.0 * s, panel.y + 4.0 * s, 110.0 * s, 50.0 * s);
        (panel, ok)
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle, metrics: &impl TextMetrics) -> Vec<HostCommand> {
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
        }
        if let Some(key) = self.info {
            match event {
                UiInput::KeyEnter | UiInput::KeyShiftEnter | UiInput::KeyEscape => {
                    self.frame.pressed = None;
                    self.info = None;
                }
                UiInput::PointerDown | UiInput::PointerUp => {
                    let (_, ok) = self.info_layout(bundle.resolve(key), metrics);
                    let hit = self.frame.hits([(INFO_OK, ok, true)]);
                    if matches!(event, UiInput::PointerDown) {
                        self.frame.pressed = hit;
                    } else if self.frame.pressed.take() == Some(INFO_OK) && hit.is_some() {
                        self.info = None;
                    }
                }
                _ => {}
            }
            return Vec::new();
        }
        self.prepare_text(metrics);
        if matches!(event, UiInput::PointerDown) {
            self.focused = match self.hit() {
                Some(id @ (1 | 3)) => id,
                _ => 0,
            };
        }
        if !matches!(event, UiInput::KeyEscape) {
            let (handled, commands) = self.input_text(&event, metrics);
            if handled {
                self.prepare_text(metrics);
                return commands;
            }
        }
        let mut commands = Vec::new();
        match event {
            UiInput::KeyEscape if !self.hosting => self.shown = false,
            UiInput::PointerDown => self.frame.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self.hit().filter(|id| Some(*id) == pressed) {
                    match id {
                        0 => self.shown = false,
                        1 | 3 => {},
                        2 => commands.push(HostCommand::ChooseColor),
                        4 => commands.push(HostCommand::Host),
                        5 => self.info = Some("@host.info"),
                        6 => {
                            self.friends_only = !self.friends_only;
                            commands.push(HostCommand::FriendsOnly(self.friends_only));
                        }
                        _ => unreachable!(),
                    }
                }
            }
            _ => {}
        }
        self.prepare_text(metrics);
        commands
    }
    pub fn draw(&mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics) {
        self.prepare_text(metrics);
        self.frame.background(list, bundle, styles, "@hostserver");
        for (id, text) in [(1, "@name"), (3, "@server.port")] {
            let b = self.rect(id);
            self.frame.label(
                list,
                bundle,
                text,
                Bounds::new(
                    b.x - 74.0 * self.frame.scale,
                    b.y,
                    70.0 * self.frame.scale,
                    b.height,
                ),
            );
        }
        self.name_editor.as_mut().unwrap().draw(list, metrics, 1.0);
        self.port_editor.as_mut().unwrap().draw(list, metrics, 1.0);
        let color = self.rect(2);
        let s = self.frame.scale;
        let state = if self.frame.pressed == Some(2) {
            "down"
        } else if color.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles.get("squarei").drawable(state).unwrap().draw(list, color, s, 1.0);
        list.color = self.color;
        list.rect(color.x + 7.0 * s, color.y + 7.0 * s, 40.0 * s, 40.0 * s);
        self.frame.button(
            list,
            bundle,
            styles,
            4,
            self.rect(4),
            if self.hosting { "@hosting" } else { "@host" },
            !self.hosting && self.port_editor.as_ref().unwrap().is_valid(),
        );
        if self.steam {
            self.frame.checkbox(
                list,
                bundle,
                styles,
                self.rect(6),
                "@steam.friendsonly",
                self.friends_only,
                !self.hosting,
            );
        } else {
            self.frame
                .button(list, bundle, styles, 5, self.rect(5), "?", !self.hosting);
        }
        self.frame.button(
            list,
            bundle,
            styles,
            0,
            self.rect(0),
            "@back",
            !self.hosting,
        );
        if let Some(key) = self.info {
            let text = bundle.resolve(key);
            let (panel, ok) = self.info_layout(text, metrics);
            styles.get("defaultDialog").drawable("stageBackground").unwrap().draw(
                list,
                Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                s,
                1.0,
            );
            list.color = Color::WHITE;
            list.nine_patch("window-empty", panel.rect(), s);
            list.text_wrapped(
                text,
                [self.frame.width / 2.0, panel.y + panel.height - 15.0 * s],
                400.0 * s,
                s,
                align::CENTER | align::TOP,
                FontKind::Default,
            );
            self.frame.button(list, bundle, styles, INFO_OK, ok, "@ok", true);
        }
        list.reset();
    }
}
