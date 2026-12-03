// Source: core/src/mindustry/ui/dialogs/HostDialog.java
use super::network_widgets::{DialogFrame, append_text};
use crate::{
    arc::{
        graphics::Color,
        settings::{SettingValue, Settings},
    },
    graphics::draw::DrawList,
    ui::{Bundle, Styles, UiInput, element::Bounds},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostCommand {
    Name(String),
    ChooseColor,
    Port(u16),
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
        }
    }
}
impl HostDialog {
    pub fn load(&mut self, settings: &Settings) {
        self.name = settings.get_string_or("name", "").into();
        self.color = Color::rgba8888(settings.get_int_or("color-0", -1) as u32);
        self.port = settings.get_int_or("port", 6567).to_string();
        self.friends_only = !settings.get_bool_or("steampublichost2", false);
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.error = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    pub fn valid_port(&self) -> Option<u16> {
        self.port.parse::<u16>().ok().filter(|port| *port != 0)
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
    pub fn input(&mut self, event: UiInput, bundle: &Bundle) -> Vec<HostCommand> {
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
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
                        1 | 3 => self.focused = id,
                        2 => return vec![HostCommand::ChooseColor],
                        4 => return self.host(bundle),
                        5 => self.info = true,
                        6 => {
                            self.friends_only = !self.friends_only;
                            return vec![HostCommand::FriendsOnly(self.friends_only)];
                        }
                        _ => unreachable!(),
                    }
                }
            }
            UiInput::KeyEnter if !self.hosting && !self.info && self.valid_port().is_some() => {
                return self.host(bundle);
            }
            UiInput::Text(text) if !self.hosting && !self.info => {
                if self.focused == 1 {
                    append_text(&mut self.name, &text, 40);
                    return vec![HostCommand::Name(self.name.clone())];
                }
                append_text(&mut self.port, &text, 5);
                return self
                    .valid_port()
                    .map(|port| vec![HostCommand::Port(port)])
                    .unwrap_or_default();
            }
            UiInput::KeyBackspace if !self.hosting && !self.info => {
                if self.focused == 1 {
                    self.name.pop();
                    return vec![HostCommand::Name(self.name.clone())];
                }
                self.port.pop();
                return self
                    .valid_port()
                    .map(|port| vec![HostCommand::Port(port)])
                    .unwrap_or_default();
            }
            UiInput::KeyTab if !self.info => self.focused = if self.focused == 1 { 3 } else { 1 },
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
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
        self.frame
            .field(list, self.rect(1), &self.name, self.focused == 1, true);
        self.frame.field(
            list,
            self.rect(3),
            &self.port,
            self.focused == 3,
            self.valid_port().is_some(),
        );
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
