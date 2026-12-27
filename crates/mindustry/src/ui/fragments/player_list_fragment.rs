// Source: core/src/mindustry/ui/fragments/PlayerListFragment.java
use crate::{
    EntityId, TeamId,
    arc::util::strings::strip_colors,
    entities::comp::player_comp::Player,
    game::{GameState, Team},
    graphics::draw::{DrawList, FontKind, align},
    net::{Net, packets::AdminAction},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::{DialogFrame, append_text},
        element::{Bounds, WHITE, rgba},
        fonts::icon_code,
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerListCommand {
    ShowBans,
    ShowAdmins,
    Spectate(EntityId),
    AdminRequest {
        player: EntityId,
        action: AdminAction,
        team: Option<TeamId>,
    },
    SetAdmin {
        player: EntityId,
        admin: bool,
    },
    VoteKick {
        player: EntityId,
        reason: String,
    },
}
/// A render snapshot of a canonical Player. No mutable player/network state is held here.
struct PlayerRow {
    id: EntityId,
    name: String,
    colored_name: String,
    team: TeamId,
    admin: bool,
    local: bool,
    alive: bool,
    icon: String,
    connected: bool,
}
enum Popup {
    Menu(EntityId),
    Confirm {
        player: EntityId,
        command: PlayerListCommand,
        key: &'static str,
    },
    Teams(EntityId),
    VoteKick {
        player: EntityId,
        reason: String,
    },
}
pub struct PlayerListFragment {
    pub shown: bool,
    pub mobile: bool,
    pub error: Option<String>,
    frame: DialogFrame,
    players: Vec<PlayerRow>,
    search: String,
    scroll: f32,
    focused: bool,
    server: bool,
    local_admin: bool,
    local_team: TeamId,
    allow_team_switch: bool,
    fog_pvp: bool,
    active: bool,
    popup: Option<Popup>,
}
impl Default for PlayerListFragment {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            error: None,
            frame: DialogFrame::default(),
            players: Vec::new(),
            search: String::new(),
            scroll: 0.0,
            focused: false,
            server: false,
            local_admin: false,
            local_team: 0,
            allow_team_switch: false,
            fog_pvp: false,
            active: false,
            popup: None,
        }
    }
}
impl PlayerListFragment {
    /// `presentation` resolves alive/icon from the real unit/core and content atlas.
    pub fn sync<'a>(
        &mut self,
        players: impl IntoIterator<Item = &'a Player>,
        local: &Player,
        state: &GameState,
        net: &Net,
        mut presentation: impl FnMut(&Player) -> (bool, String),
    ) {
        self.active = net.active() && state.is_game();
        self.server = net.server();
        self.local_admin = local.admin;
        self.local_team = local.team;
        self.allow_team_switch =
            !state.is_campaign() && (state.rules.pvp || state.rules.infinite_resources);
        self.fog_pvp = state.rules.fog && state.rules.pvp;
        self.players = players
            .into_iter()
            .map(|player| {
                let (alive, icon) = presentation(player);
                PlayerRow {
                    id: player.id,
                    name: player.name.clone().unwrap(),
                    colored_name: player.colored_name(),
                    team: player.team,
                    admin: player.admin,
                    local: player.local,
                    alive,
                    icon,
                    connected: player.local
                        || !net.server()
                        || net
                            .connections
                            .values()
                            .any(|connection| connection.player == Some(player.id)),
                }
            })
            .collect();
        self.players
            .sort_by_key(|player| (player.team, !player.admin));
        if !self.active && self.shown {
            self.toggle();
        } else if self.shown {
            self.scroll = self.scroll.min(self.max_scroll());
        }
        let selected = match &self.popup {
            Some(Popup::Menu(id) | Popup::Teams(id)) => Some(*id),
            Some(Popup::Confirm { player, .. } | Popup::VoteKick { player, .. }) => Some(*player),
            None => None,
        };
        if selected.is_some_and(|id| !self.players.iter().any(|player| player.id == id)) {
            self.popup = None;
        }
    }
    pub fn show(&mut self) {
        if self.active {
            self.shown = true;
            self.error = None;
        }
    }
    pub fn toggle(&mut self) {
        if self.shown {
            self.shown = false;
            self.search.clear();
            self.focused = false;
            self.scroll = 0.0;
            self.frame.pressed = None;
            self.popup = None;
        } else {
            self.show();
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.scroll = self.scroll.min(self.max_scroll());
    }
    pub fn request_failed(&mut self, error: String) {
        self.error = Some(error);
    }
    fn player(&self, id: EntityId) -> &PlayerRow {
        self.players.iter().find(|player| player.id == id).unwrap()
    }
    fn can_manage(&self, player: &PlayerRow) -> bool {
        (self.server || self.local_admin && (!player.admin || player.local))
            && (self.allow_team_switch || !player.local)
    }
    fn can_vote(&self, player: &PlayerRow) -> bool {
        !self.can_manage(player)
            && !player.local
            && !player.admin
            && !self.server
            && self.players.len() >= 3
            && self.local_team == player.team
    }
    fn can_view(&self, player: &PlayerRow) -> bool {
        !(self.fog_pvp && player.team != self.local_team)
    }
    fn visible(&self) -> Vec<&PlayerRow> {
        let query = self.search.to_lowercase();
        self.players
            .iter()
            .filter(|player| {
                query.is_empty() || strip_colors(&player.name.to_lowercase()).contains(&query)
            })
            .take_while(|player| player.connected)
            .collect()
    }
    fn panel(&self) -> Bounds {
        self.frame
            .center(if self.mobile { 404.0 } else { 524.0 }, 650.0)
    }
    fn pane(&self) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        Bounds::new(
            p.x + 14.0 * s,
            p.y + 74.0 * s,
            p.width - 28.0 * s,
            p.height - 190.0 * s,
        )
    }
    fn max_scroll(&self) -> f32 {
        let height = (self.visible().len() as f32 * 64.0 + 5.0) * self.frame.scale;
        (height - self.pane().height).max(0.0)
    }
    fn search_bounds(&self) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        Bounds::new(
            p.x + 22.0 * s,
            p.y + p.height - 108.0 * s,
            p.width - 44.0 * s,
            50.0 * s,
        )
    }
    fn row(&self, index: usize) -> Bounds {
        let p = self.pane();
        let s = self.frame.scale;
        Bounds::new(
            p.x + 13.0 * s,
            p.y + p.height + self.scroll - (index + 1) as f32 * 64.0 * s,
            p.width - 26.0 * s,
            64.0 * s,
        )
    }
    fn menu_buttons(&self, player: &PlayerRow) -> Vec<(usize, Bounds, bool)> {
        let mut ids = Vec::new();
        if !player.local {
            ids.extend([10, 11, 12]);
        }
        if self.allow_team_switch {
            ids.push(13);
        }
        if self.server && !player.local {
            ids.push(14);
        }
        ids.push(20);
        let count = ids.len() as f32;
        let p = self.frame.center(220.0, count * 61.0 + 44.0);
        let s = self.frame.scale;
        let step = (p.height - 44.0 * s) / count;
        ids.into_iter()
            .enumerate()
            .map(|(index, id)| {
                let y = p.y + (count - index as f32 - 1.0) * step + 3.0 * s;
                (id, Bounds::new(p.x, y, p.width, step - 6.0 * s), true)
            })
            .collect()
    }
    fn panel_button(&self, index: usize) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        let w = (p.width - 20.0 * s) / 3.0;
        Bounds::new(
            p.x + 10.0 * s + index as f32 * w,
            p.y + 10.0 * s,
            w - 4.0 * s,
            50.0 * s,
        )
    }
    fn buttons(&self) -> Vec<(usize, Bounds, bool)> {
        let s = self.frame.scale;
        if let Some(popup) = &self.popup {
            return match popup {
                Popup::Menu(id) => self.menu_buttons(self.player(*id)),
                Popup::Confirm { .. } | Popup::VoteKick { .. } => vec![
                    (20, self.frame.footer(0, 2), true),
                    (21, self.frame.footer(1, 2), Self::can_confirm(popup)),
                ],
                Popup::Teams(_) => {
                    let p = self.frame.center(180.0, 180.0);
                    let mut values = vec![(20, self.frame.footer(0, 1), true)];
                    for (index, _) in Team::base_teams().iter().enumerate() {
                        values.push((
                            30 + index,
                            Bounds::new(
                                p.x + (index % 3) as f32 * 60.0 * s,
                                p.y + p.height - (index / 3 + 1) as f32 * 60.0 * s,
                                50.0 * s,
                                50.0 * s,
                            ),
                            true,
                        ));
                    }
                    values
                }
            };
        }
        let mut buttons = vec![
            (0, self.panel_button(2), true),
            (1, self.panel_button(0), self.server),
            (2, self.panel_button(1), self.server),
            (3, self.search_bounds(), true),
        ];
        let p = self.pane();
        for (index, player) in self.visible().into_iter().enumerate() {
            let row = self.row(index);
            if row.y + row.height <= p.y || row.y >= p.y + p.height {
                continue;
            }
            let y = row.y.max(p.y);
            let h = (row.y + 50.0 * s).min(p.y + p.height) - y;
            buttons.push((
                100 + index * 2,
                Bounds::new(row.x, y, 50.0 * s, h),
                player.alive && self.can_view(player),
            ));
            buttons.push((
                101 + index * 2,
                Bounds::new(row.x + row.width - 50.0 * s, y, 50.0 * s, h),
                self.can_manage(player) || self.can_vote(player),
            ));
        }
        buttons
    }
    fn can_confirm(popup: &Popup) -> bool {
        match popup {
            Popup::Confirm { .. } => true,
            Popup::VoteKick { reason, .. } => !reason.is_empty(),
            _ => false,
        }
    }
    fn activate(&mut self, id: usize) -> Vec<PlayerListCommand> {
        match id {
            0 => self.toggle(),
            1 => return vec![PlayerListCommand::ShowBans],
            2 => return vec![PlayerListCommand::ShowAdmins],
            3 => self.focused = true,
            10..=14 => {
                let Some(Popup::Menu(player_id)) = self.popup else {
                    unreachable!()
                };
                let player = self.player(player_id);
                match id {
                    10 | 11 => {
                        self.popup = Some(Popup::Confirm {
                            player: player_id,
                            command: PlayerListCommand::AdminRequest {
                                player: player_id,
                                action: if id == 10 {
                                    AdminAction::Ban
                                } else {
                                    AdminAction::Kick
                                },
                                team: None,
                            },
                            key: if id == 10 {
                                "confirmban"
                            } else {
                                "confirmkick"
                            },
                        })
                    }
                    12 => {
                        self.popup = None;
                        return vec![PlayerListCommand::AdminRequest {
                            player: player_id,
                            action: AdminAction::Trace,
                            team: None,
                        }];
                    }
                    13 => self.popup = Some(Popup::Teams(player_id)),
                    14 => {
                        self.popup = Some(Popup::Confirm {
                            player: player_id,
                            command: PlayerListCommand::SetAdmin {
                                player: player_id,
                                admin: !player.admin,
                            },
                            key: if player.admin {
                                "confirmunadmin"
                            } else {
                                "confirmadmin"
                            },
                        })
                    }
                    _ => unreachable!(),
                }
            }
            20 => self.popup = None,
            21 => match self.popup.take().unwrap() {
                Popup::Confirm { command, .. } => return vec![command],
                Popup::VoteKick { player, reason } => {
                    return vec![PlayerListCommand::VoteKick { player, reason }];
                }
                _ => unreachable!(),
            },
            30..=99 => {
                let Some(Popup::Teams(player)) = self.popup.take() else {
                    unreachable!()
                };
                return vec![PlayerListCommand::AdminRequest {
                    player,
                    action: AdminAction::SwitchTeam,
                    team: Some(Team::base_teams()[id - 30].id),
                }];
            }
            100.. => {
                let player = self.visible()[(id - 100) / 2];
                if id % 2 == 0 {
                    return vec![PlayerListCommand::Spectate(player.id)];
                }
                self.popup = Some(if self.can_manage(player) {
                    Popup::Menu(player.id)
                } else {
                    Popup::VoteKick {
                        player: player.id,
                        reason: String::new(),
                    }
                });
            }
            _ => unreachable!(),
        }
        Vec::new()
    }
    pub fn input(&mut self, event: UiInput, _bundle: &Bundle) -> Vec<PlayerListCommand> {
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => self.frame.pressed = self.frame.hits(self.buttons()),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self
                    .frame
                    .hits(self.buttons())
                    .filter(|id| Some(*id) == pressed)
                {
                    return self.activate(id);
                }
            }
            UiInput::KeyEscape => {
                if self.popup.take().is_none() {
                    self.toggle();
                }
            }
            UiInput::KeyEnter | UiInput::KeyShiftEnter
                if self.popup.as_ref().is_some_and(Self::can_confirm) =>
            {
                return self.activate(21);
            }
            UiInput::Text(text) => {
                if let Some(Popup::VoteKick { reason, .. }) = &mut self.popup {
                    append_text(reason, &text, 32);
                } else if self.popup.is_none() && self.focused {
                    append_text(&mut self.search, &text, 40);
                    self.scroll = 0.0;
                }
            }
            UiInput::KeyBackspace => {
                if let Some(Popup::VoteKick { reason, .. }) = &mut self.popup {
                    reason.pop();
                } else if self.popup.is_none() && self.focused {
                    self.search.pop();
                    self.scroll = 0.0;
                }
            }
            UiInput::Scroll { amount } if self.popup.is_none() => {
                // Arc's scroll event is the negative of the native wheel axis.
                self.scroll = (self.scroll - amount * self.pane().height * 0.9 / 4.0)
                    .clamp(0.0, self.max_scroll());
            }
            _ => {}
        }
        Vec::new()
    }
    fn draw_popup(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, popup: &Popup) {
        let s = self.frame.scale;
        match popup {
            Popup::Menu(id) => {
                let player = self.player(*id);
                styles.get("defaultDialog").drawable("stageBackground").unwrap().draw(
                    list,
                    Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                    s,
                    1.0,
                );
                let buttons = self.menu_buttons(player);
                let top = buttons[0].1;
                let y = top.y + top.height + 7.0 * s;
                list.color = WHITE;
                list.text(
                    &player.colored_name,
                    [self.frame.width / 2.0, y + 21.0 * s],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
                list.color = rgba(0xffd37fff);
                list.rect(top.x, y, top.width, 3.0 * s);
                for (id, b, _) in buttons {
                    let (text, icon) = match id {
                        10 => ("@player.ban", "hammer"),
                        11 => ("@player.kick", "cancel"),
                        12 => ("@player.trace", "zoom"),
                        13 => ("@player.team", "redo"),
                        14 => ("@player.admin", "admin"),
                        20 => ("@back", "left"),
                        _ => unreachable!(),
                    };
                    let state = if self.frame.pressed == Some(id) {
                        "down"
                    } else if id == 14 && player.admin {
                        "checked"
                    } else if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    };
                    let style = if id == 14 { "togglet" } else { "defaultt" };
                    styles.get(style).drawable(state).unwrap().draw(list, b, s, 1.0);
                    let mid = b.y + b.height / 2.0;
                    list.color = WHITE;
                    crate::ui::icon_draw::centered(
                        list,
                        icon_code(icon).unwrap(),
                        [b.x + 25.0 * s, mid],
                    );
                    list.text(
                        bundle.resolve(text),
                        [b.x + b.width / 2.0 + 17.0 * s, mid],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            }
            Popup::Confirm { player, key, .. } => {
                self.frame.background(list, bundle, styles, "@confirm");
                self.frame.label(
                    list,
                    bundle,
                    &bundle.format(key, &[&self.player(*player).name]),
                    self.frame.center(if self.mobile { 400.0 } else { 500.0 }, 100.0),
                );
            }
            Popup::VoteKick { player, reason } => {
                self.frame.background(list, bundle, styles, "@votekick.reason");
                let b = self.frame.center(400.0, 50.0);
                self.frame.label(
                    list,
                    bundle,
                    &bundle.format("votekick.reason.message", &[&self.player(*player).name]),
                    Bounds::new(b.x, b.y + b.height + 20.0 * s, b.width, 80.0 * s),
                );
                self.frame.field(list, b, reason, true, true);
            }
            Popup::Teams(id) => {
                let player = self.player(*id);
                let title = format!("{}: {}", bundle.resolve("@player.team"), player.name);
                self.frame.background(list, bundle, styles, &title);
                for (button, b, _) in self.buttons() {
                    if button == 20 {
                        self.frame.button(list, bundle, styles, button, b, "@back", true);
                        continue;
                    }
                    let team = &Team::base_teams()[button - 30];
                    let state = if self.frame.pressed == Some(button) {
                        "down"
                    } else if team.id == player.team {
                        "checked"
                    } else if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    };
                    styles.get("clearNoneTogglei").drawable(state).unwrap().draw(list, b, s, 1.0);
                    list.color = team.color;
                    list.rect(b.x + 4.0 * s, b.y + 4.0 * s, b.width - 8.0 * s, b.height - 8.0 * s);
                }
            }
        }
        if matches!(popup, Popup::Confirm { .. } | Popup::VoteKick { .. }) {
            for (id, b, enabled) in self.buttons() {
                self.frame.button(
                        list,
                        bundle,
                        styles,
                        id,
                        b,
                        if id == 20 { "@cancel" } else { "@ok" },
                        enabled,
                    );
            }
        }
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let p = self.panel();
        let s = self.frame.scale;
        list.color = WHITE;
        list.nine_patch("button-trans", p.rect(), s);
        list.color = WHITE;
        list.text(
            bundle.format(
                if self.players.len() == 1 {
                    "players.single"
                } else {
                    "players"
                },
                &[&self.players.len().to_string()],
            ),
            [p.x + p.width / 2.0, p.y + p.height - 28.0 * s],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        self.frame.field(
            list,
            self.search_bounds(),
            if self.search.is_empty() {
                bundle.resolve("@players.search")
            } else {
                &self.search
            },
            self.focused,
            true,
        );
        let pane = self.pane();
        list.push_clip(pane.rect());
        let visible = self.visible();
        if visible.is_empty() {
            self.frame.label(list, bundle, "@players.notfound", pane);
        }
        for (index, player) in visible.into_iter().enumerate() {
            let row = self.row(index);
            let team = Team::get(player.team.into());
            list.color = WHITE;
            list.nine_patch("underline", row.rect(), s);
            list.color = team.color;
            let icon = Bounds::new(row.x, row.y, 50.0 * s, 50.0 * s);
            let [x, y] = self.frame.pointer;
            if self.popup.is_none() && self.can_view(player) && pane.contains(x, y) && icon.contains(x, y) {
                list.color.mul(1.3);
            }
            list.rect(row.x, row.y, 50.0 * s, 50.0 * s);
            list.color = rgba(0x252525ff);
            list.rect(row.x + 4.0 * s, row.y + 4.0 * s, 42.0 * s, 42.0 * s);
            list.color = WHITE;
            list.sprite(
                &player.icon,
                row.x + 25.0 * s,
                row.y + 25.0 * s,
                34.0 * s,
                34.0 * s,
                0.0,
            );
            let manage = self.can_manage(player);
            let has_button = manage || self.can_vote(player);
            let admin = player.admin && (player.local || !self.server);
            let mut right = row.x + row.width;
            if has_button {
                right -= 50.0 * s;
            }
            if admin {
                right -= 40.0 * s;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code("admin").unwrap(),
                    [right + 17.5 * s, row.y + 25.0 * s],
                );
            }
            list.text_wrapped(
                &player.colored_name,
                [row.x + 60.0 * s, row.y + 46.0 * s],
                right - row.x - 70.0 * s,
                s,
                align::LEFT | align::TOP,
                FontKind::Outline,
            );
            if has_button {
                self.frame.icon_button(
                    list,
                    styles,
                    101 + index * 2,
                    Bounds::new(row.x + row.width - 50.0 * s, row.y, 50.0 * s, 50.0 * s),
                    if manage { "menu" } else { "hammer" },
                    "emptyi",
                    true,
                    false,
                );
            }
        }
        list.pop_clip();
        for (index, id, text) in [
            (0, 1, "@server.bans"),
            (1, 2, "@server.admins"),
            (2, 0, "@close"),
        ] {
            self.frame.button(
                list,
                bundle,
                styles,
                id,
                self.panel_button(index),
                text,
                id == 0 || self.server,
            );
        }
        if let Some(error) = &self.error {
            self.frame.label(
                list,
                bundle,
                error,
                Bounds::new(p.x, p.y - 50.0 * s, p.width, 44.0 * s),
            );
        }
        if let Some(popup) = &self.popup {
            self.draw_popup(list, bundle, styles, popup);
        }
        list.reset();
    }
}
