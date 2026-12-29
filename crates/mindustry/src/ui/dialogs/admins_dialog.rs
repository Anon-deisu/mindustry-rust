// Source: core/src/mindustry/ui/dialogs/AdminsDialog.java
use super::{network_widgets::DialogFrame, settings_menu_dialog::SettingsScroll};
use crate::{
    graphics::draw::{DrawList, FontKind, align},
    net::administration::{Administration, PlayerInfo},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE},
        menus::{MenuCommand, Menus},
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
    pub(super) scroll: SettingsScroll,
    error: Option<String>,
}
impl Default for AdminsDialog {
    fn default() -> Self {
        Self {
            shown: false,
            banned: false,
            frame: DialogFrame::default(),
            rows: Vec::new(),
            scroll: SettingsScroll::default(),
            error: None,
        }
    }
}
impl AdminsDialog {
    pub fn show(&mut self) {
        self.shown = true;
        self.scroll = SettingsScroll::default();
        self.frame.pressed = None;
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
        self.error = None;
        self.scroll = SettingsScroll::default();
        self.sync(admins);
    }
    pub fn operation_failed(&mut self, message: String) {
        self.error = Some(message);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.scroll.resize(self.pane(), self.content_height());
    }
    fn content_height(&self) -> f32 {
        self.rows.len() as f32 * 80.0 * self.frame.scale
    }
    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        let available = self.frame.height - 154.0 * s;
        let content = self.content_height();
        let width = if content > available { 400.0 + SettingsScroll::WIDTH } else { 400.0 };
        let mut pane = self.frame.center(width, content.max(40.0 * s).min(available) / s);
        pane.y += 5.0 * s;
        pane
    }
    fn row(&self, index: usize) -> Bounds {
        let pane = self.pane();
        let height = self.content_height();
        Bounds::new(
            pane.x,
            pane.y + pane.height + self.scroll.offset(pane, height)
                - (index + 1) as f32 * 80.0 * self.frame.scale,
            SettingsScroll::content_width(pane, height, self.frame.scale),
            80.0 * self.frame.scale,
        )
    }
    fn buttons(&self) -> Vec<(usize, Bounds, bool)> {
        let pane = self.pane();
        let mut values = vec![(0, self.frame.close_button(), true)];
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
                    true,
                ));
            }
        }
        values
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle, menus: &mut Menus) {
        let pane = self.pane();
        let content = self.content_height();
        match event {
            UiInput::PointerMoved { x, y } => {
                if self.scroll.drag(self.frame.pointer, [x, y], pane, content, self.frame.scale) {
                    self.frame.pressed = None;
                }
                self.frame.pointer = [x, y];
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits(self.buttons());
                if self.scroll.press(self.frame.pointer, pane, content, self.frame.scale) {
                    self.frame.pressed = None;
                }
            }
            UiInput::PointerUp => {
                self.scroll.release();
                let pressed = self.frame.pressed.take();
                if let Some(hit) = self
                    .frame
                    .hits(self.buttons())
                    .filter(|hit| Some(*hit) == pressed)
                {
                    match hit {
                        0 => self.shown = false,
                        row => {
                            let info = &self.rows[row - 10];
                            let (message, command) = if self.banned {
                                ("@confirmunban".into(), AdministrationCommand::UnbanId(info.id.clone()))
                            } else {
                                (
                                    bundle.format("confirmunadmin", &[&info.last_name]),
                                    AdministrationCommand::Unadmin(info.id.clone()),
                                )
                            };
                            menus.confirm("@confirm", message, MenuCommand::Administration(command));
                        }
                    }
                }
            }
            UiInput::KeyEscape => self.shown = false,
            UiInput::Scroll { amount } => {
                self.scroll.wheel(amount, pane, content);
            }
            _ => {}
        }
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        self.frame.background(
            list,
            bundle,
            styles,
            if self.banned {
                "@server.bans"
            } else {
                "@server.admins"
            },
        );
        let pane = self.pane();
        let s = self.frame.scale;
        {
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
                list.text_wrapped(
                    label,
                    [row.x + 14.0 * s, row.y + row.height / 2.0],
                    row.width - row.height - 24.0 * s,
                    s,
                    align::LEFT,
                    FontKind::Default,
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
                    true,
                    false,
                );
            }
            list.pop_clip();
            self.scroll.draw(list, styles, pane, self.content_height(), s);
            self.frame.text_button(
                list,
                bundle,
                styles,
                0,
                self.frame.close_button(),
                "@back",
                Some("left"),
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
