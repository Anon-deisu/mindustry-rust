// Source: core/src/mindustry/ui/dialogs/HostDialog.java
use super::network_widgets::DialogFrame;
use crate::{
    arc::{
        graphics::Color,
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
        settings::{SettingValue, Settings},
        util::strings::parse_int,
    },
    graphics::draw::DrawList,
    ui::{Bundle, Styles, UiInput, element::{Bounds, TextMetrics}, menu_builder::MenuAssetSource},
};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostCommand {
    Name(String),
    ChooseColor,
    Port(i32),
    FriendsOnly(bool),
    Host { port: u16 },
}

pub struct HostDialog {
    pub shown: bool,
    pub steam: bool,
    pub name: String,
    pub color: Color,
    pub port: String,
    pub friends_only: bool,
    pub hosting: bool,
    pub error: Option<String>,
    frame: DialogFrame,
    focused: usize,
    info: bool,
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
            error: None,
            frame: DialogFrame::default(),
            focused: 1,
            info: false,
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
        if !self.shown || self.hosting || self.info { return None; }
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
        let active = self.shown && !self.hosting && !self.info;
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
                        let port = parse_int(&String::from_utf16_lossy(text), i32::MIN);
                        (1..=65535).contains(&port)
                    })));
                }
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
        if !self.shown || self.hosting || self.info { return (false, Vec::new()); }
        let editor = match self.focused {
            1 => self.name_editor.as_mut().unwrap(),
            3 => self.port_editor.as_mut().unwrap(),
            _ => return (false, Vec::new()),
        };
        let response = editor.input(event, metrics);
        let mut commands = Vec::new();
        if response.changed {
            let text = editor.text().unwrap();
            if self.focused == 1 {
                self.name = text;
                self.name_source = self.name.clone();
                commands.push(HostCommand::Name(self.name.clone()));
            } else {
                self.port = text;
                self.port_source = self.port.clone();
                // Java's changed callback writes every parse result. Validity
                // only controls the Host button and its submitted u16 value.
                commands.push(HostCommand::Port(parse_int(&self.port, 6567)));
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
        self.name = settings.get_string_or("name", "").into();
        self.color = Color::rgba8888(settings.get_int_or("color-0", -1) as u32);
        self.port = settings.get_int_or("port", 6567).to_string();
        self.friends_only = !settings.get_bool_or("steampublichost2", false);
        self.name_editor = None;
        self.port_editor = None;
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.error = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    pub fn valid_port(&self) -> Option<u16> {
        let port = parse_int(&self.port, i32::MIN);
        (1..=65535).contains(&port).then_some(port as u16)
    }
    pub fn hosted(&mut self) {
        self.hosting = false;
        self.shown = false;
    }
    pub fn hosting_failed(&mut self, error: String) {
        self.hosting = false;
        self.error = Some(error);
    }
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }
    pub fn show_info_once(&mut self, settings: &mut Settings) {
        if !self.steam && !settings.get_bool_or("hostinfo", false) {
            settings.put("hostinfo", SettingValue::Bool(true));
            self.info = true;
        }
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
        if self.info {
            return self.frame.hits([(0, self.rect(0), true)]);
        }
        self.frame.hits((0..=6).map(|id| {
            (
                id,
                self.rect(id),
                !self.hosting
                    && match id {
                        4 => self.valid_port().is_some(),
                        5 => !self.steam,
                        6 => self.steam,
                        _ => true,
                    },
            )
        }))
    }
    fn host(&mut self, bundle: &Bundle) -> Vec<HostCommand> {
        if self.name.trim().is_empty() {
            self.error = Some(bundle.resolve("@noname").into());
            return Vec::new();
        }
        self.hosting = true;
        self.error = None;
        vec![HostCommand::Host {
            port: self.valid_port().unwrap(),
        }]
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle, metrics: &impl TextMetrics) -> Vec<HostCommand> {
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
        }
        if matches!(event, UiInput::PointerDown) && !self.hosting && !self.info {
            if let Some(id @ (1 | 3)) = self.hit() {
                self.focused = id;
            }
        }
        self.prepare_text(metrics);
        let enter = matches!(event, UiInput::KeyEnter | UiInput::KeyShiftEnter
            | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }));
        let field_pointer = !matches!(event, UiInput::PointerDown)
            || matches!(self.hit(), Some(1 | 3));
        if !enter && !matches!(event, UiInput::KeyEscape) && field_pointer {
            let (handled, commands) = self.input_text(&event, metrics);
            if handled {
                self.prepare_text(metrics);
                return commands;
            }
        }
        let mut commands = Vec::new();
        match event {
            UiInput::KeyEscape if !self.hosting => {
                if self.info {
                    self.info = false;
                } else {
                    self.shown = false;
                }
            }
            UiInput::PointerDown => self.frame.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self.hit().filter(|id| Some(*id) == pressed) {
                    match id {
                        0 if self.info => self.info = false,
                        0 => self.shown = false,
                        1 | 3 => {},
                        2 => commands.push(HostCommand::ChooseColor),
                        4 => commands = self.host(bundle),
                        5 => self.info = true,
                        6 => {
                            self.friends_only = !self.friends_only;
                            commands.push(HostCommand::FriendsOnly(self.friends_only));
                        }
                        _ => unreachable!(),
                    }
                }
            }
            _ if enter && !self.hosting && !self.info && self.valid_port().is_some() => {
                commands = self.host(bundle);
            }
            _ => {}
        }
        self.prepare_text(metrics);
        commands
    }
    pub fn draw(&mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics) {
        self.prepare_text(metrics);
        self.frame.background(list, bundle, styles, "@hostserver");
        if self.info {
            self.frame
                .label(list, bundle, "@host.info", self.frame.center(500.0, 240.0));
            self.frame
                .button(list, bundle, styles, 0, self.rect(0), "@ok", true);
            list.reset();
            return;
        }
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
        list.color = self.color;
        list.rect(color.x, color.y, color.width, color.height);
        self.frame.button(
            list,
            bundle,
            styles,
            4,
            self.rect(4),
            if self.hosting { "@hosting" } else { "@host" },
            !self.hosting && self.valid_port().is_some(),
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
        if let Some(error) = &self.error {
            let b = self.rect(4);
            self.frame.label(
                list,
                bundle,
                error,
                Bounds::new(
                    b.x,
                    b.y - 60.0 * self.frame.scale,
                    b.width,
                    50.0 * self.frame.scale,
                ),
            );
        }
        list.reset();
    }
}
