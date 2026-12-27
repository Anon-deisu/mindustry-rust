// Source: core/src/mindustry/ui/dialogs/AdminsDialog.java
use super::network_widgets::DialogFrame;
use crate::{
    graphics::draw::DrawList,
    net::administration::{Administration, PlayerInfo},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE},
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdministrationCommand {
    Unadmin(String),
    UnbanId(String),
    UnbanIp(String),
}
impl AdministrationCommand {
    /// The application passes NetServer.admins, then updates canonical online
    /// players and persists that same store. The dialog has no Administration.
    pub fn apply(&self, admins: &mut Administration) -> bool {
        match self {
            Self::Unadmin(id) => admins.unadmin_player(id),
            Self::UnbanId(id) => admins.unban_player_id(id),
            Self::UnbanIp(ip) => admins.unban_player_ip(ip),
        }
    }
}

pub struct AdminsDialog {
    pub shown: bool,
    pub(crate) banned: bool,
    frame: DialogFrame,
    rows: Vec<PlayerInfo>,
    scroll: f32,
    confirm: Option<(String, String)>,
    pending: bool,
    error: Option<String>,
}
impl Default for AdminsDialog {
    fn default() -> Self {
        Self {
            shown: false,
            banned: false,
            frame: DialogFrame::default(),
            rows: Vec::new(),
            scroll: 0.0,
            confirm: None,
            pending: false,
            error: None,
        }
    }
}
impl AdminsDialog {
    pub fn show(&mut self) {
        self.shown = true;
        self.scroll = 0.0;
        self.confirm = None;
        self.error = None;
    }
    pub fn sync(&mut self, admins: &Administration) {
        self.rows = if self.banned {
            admins.get_banned()
        } else {
            admins.get_admins()
        }
        .into_iter()
        .cloned()
        .collect();
    }
    pub fn operation_completed(&mut self, admins: &Administration) {
        self.pending = false;
        self.confirm = None;
        self.error = None;
        self.scroll = 0.0;
        self.sync(admins);
    }
    pub fn operation_failed(&mut self, message: String) {
        self.pending = false;
        self.error = Some(message);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    fn pane(&self) -> Bounds {
        self.frame.center(
            400.0,
            (self.frame.height / self.frame.scale - 180.0).min(640.0),
        )
    }
    fn row(&self, index: usize) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x,
            pane.y + pane.height + self.scroll - (index + 1) as f32 * 80.0 * self.frame.scale,
            pane.width,
            80.0 * self.frame.scale,
        )
    }
    fn buttons(&self) -> Vec<(usize, Bounds, bool)> {
        if self.confirm.is_some() {
            return vec![
                (1, self.frame.footer(0, 2), !self.pending),
                (2, self.frame.footer(1, 2), !self.pending),
            ];
        }
        let pane = self.pane();
        let mut values = vec![(0, self.frame.footer(0, 1), true)];
        for index in 0..self.rows.len() {
            let row = self.row(index);
            if row.y < pane.y + pane.height && row.y + row.height > pane.y {
                values.push((
                    10 + index,
                    Bounds::new(
                        row.x + row.width - row.height,
                        row.y.max(pane.y),
                        row.height,
                        (row.y + row.height).min(pane.y + pane.height) - row.y.max(pane.y),
                    ),
                    !self.pending,
                ));
            }
        }
        values
    }
    fn accept(&mut self) -> Vec<AdministrationCommand> {
        let (id, _) = self.confirm.as_ref().unwrap();
        self.pending = true;
        vec![if self.banned {
            AdministrationCommand::UnbanId(id.clone())
        } else {
            AdministrationCommand::Unadmin(id.clone())
        }]
    }
    pub fn input(&mut self, event: UiInput, _bundle: &Bundle) -> Vec<AdministrationCommand> {
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => self.frame.pressed = self.frame.hits(self.buttons()),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(hit) = self
                    .frame
                    .hits(self.buttons())
                    .filter(|hit| Some(*hit) == pressed)
                {
                    match hit {
                        0 => self.shown = false,
                        1 => self.confirm = None,
                        2 => return self.accept(),
                        row => {
                            let info = &self.rows[row - 10];
                            self.confirm = Some((info.id.clone(), info.last_name.clone()));
                        }
                    }
                }
            }
            UiInput::KeyEscape if !self.pending => {
                if self.confirm.take().is_none() {
                    self.shown = false;
                }
            }
            UiInput::KeyEnter if self.confirm.is_some() && !self.pending => return self.accept(),
            UiInput::Scroll { amount } if self.confirm.is_none() => {
                self.scroll = (self.scroll + amount * 40.0 * self.frame.scale).clamp(
                    0.0,
                    (self.rows.len() as f32 * 80.0 * self.frame.scale - self.pane().height)
                        .max(0.0),
                );
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        self.frame.background(
            list,
            bundle,
            styles,
            if self.confirm.is_some() {
                "@confirm"
            } else if self.banned {
                "@server.bans"
            } else {
                "@server.admins"
            },
        );
        let pane = self.pane();
        if let Some((_, name)) = &self.confirm {
            let message = if self.banned {
                bundle.resolve("@confirmunban").into()
            } else {
                bundle.format("confirmunadmin", &[name])
            };
            self.frame
                .message(list, &message, self.frame.center(500.0, 100.0));
            self.frame.button(
                list,
                bundle,
                styles,
                1,
                self.frame.footer(0, 2),
                "@cancel",
                !self.pending,
            );
            self.frame.button(
                list,
                bundle,
                styles,
                2,
                self.frame.footer(1, 2),
                "@ok",
                !self.pending,
            );
        } else {
            list.push_clip(pane.rect());
            if self.rows.is_empty() {
                self.frame.message(
                    list,
                    bundle.resolve(if self.banned {
                        "@server.bans.none"
                    } else {
                        "@server.admins.none"
                    }),
                    pane,
                );
            }
            for (index, info) in self.rows.iter().enumerate() {
                let row = self.row(index);
                list.color = WHITE;
                list.nine_patch("button", row.rect(), self.frame.scale);
                let label = if self.banned {
                    format!(
                        "IP: [lightgray]{}\n[]Name: [lightgray]{}",
                        info.last_ip, info.last_name
                    )
                } else {
                    format!("[lightgray]{}", info.last_name)
                };
                self.frame.label(
                    list,
                    bundle,
                    &label,
                    Bounds::new(
                        row.x + 14.0 * self.frame.scale,
                        row.y + 14.0 * self.frame.scale,
                        row.width - row.height - 24.0 * self.frame.scale,
                        row.height - 28.0 * self.frame.scale,
                    ),
                );
                self.frame.icon_button(
                    list,
                    styles,
                    index + 10,
                    Bounds::new(
                        row.x + row.width - row.height,
                        row.y,
                        row.height,
                        row.height,
                    ),
                    "cancel",
                    "defaulti",
                    !self.pending,
                    false,
                );
            }
            list.pop_clip();
            self.frame.button(
                list,
                bundle,
                styles,
                0,
                self.frame.footer(0, 1),
                "@back",
                true,
            );
        }
        if let Some(error) = &self.error {
            self.frame.label(
                list,
                bundle,
                error,
                Bounds::new(
                    pane.x,
                    82.0 * self.frame.scale,
                    pane.width,
                    60.0 * self.frame.scale,
                ),
            );
        }
        list.reset();
    }
}
