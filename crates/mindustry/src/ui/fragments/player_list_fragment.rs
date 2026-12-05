// Source: core/src/mindustry/ui/fragments/PlayerListFragment.java
use crate::{
    EntityId, TeamId,
    arc::{graphics::Color, util::strings::strip_colors},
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
    team: TeamId,
    color: Color,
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
                    name: player.colored_name(),
                    team: player.team,
                    color: player.color,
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
        if !self.active {
            self.shown = false;
            self.popup = None;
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
            self.popup = None;
        } else {
            self.show();
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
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
    fn visible(&self) -> Vec<&PlayerRow> {
        self.players
            .iter()
            .filter(|player| {
                strip_colors(&player.name)
                    .to_lowercase()
                    .contains(&self.search.to_lowercase())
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
    fn menu_button(&self, index: usize) -> Bounds {
        let p = self.frame.center(240.0, 400.0);
        let s = self.frame.scale;
        Bounds::new(
            p.x + 10.0 * s,
            p.y + p.height - (index + 1) as f32 * 61.0 * s,
            p.width - 20.0 * s,
            55.0 * s,
        )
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
                Popup::Menu(id) => {
                    let player = self.player(*id);
                    vec![
                        (10, self.menu_button(0), !player.local),
                        (11, self.menu_button(1), !player.local),
                        (12, self.menu_button(2), !player.local),
                        (13, self.menu_button(3), self.allow_team_switch),
                        (14, self.menu_button(4), self.server && !player.local),
                        (20, self.menu_button(5), true),
                    ]
                }
                Popup::Confirm { .. } | Popup::VoteKick { .. } => vec![
                    (20, self.frame.footer(0, 2), true),
                    (21, self.frame.footer(1, 2), true),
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
                player.alive && !(self.fog_pvp && player.team != self.local_team),
            ));
            buttons.push((
                101 + index * 2,
                Bounds::new(row.x + row.width - 50.0 * s, y, 50.0 * s, h),
                self.can_manage(player) || self.can_vote(player),
            ));
        }
        buttons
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
            UiInput::KeyEnter
                if matches!(
                    self.popup,
                    Some(Popup::Confirm { .. } | Popup::VoteKick { .. })
                ) =>
            {
                return self.activate(21);
            }
            UiInput::Text(text) => {
                if let Some(Popup::VoteKick { reason, .. }) = &mut self.popup {
                    append_text(reason, &text, 150);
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
                self.scroll = (self.scroll + amount * 40.0 * self.frame.scale).clamp(
                    0.0,
                    (self.visible().len() as f32 * 64.0 * self.frame.scale - self.pane().height)
                        .max(0.0),
                );
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let p = self.panel();
        let s = self.frame.scale;
        list.color = rgba(0x252525ee);
        list.nine_patch("button-trans", p.rect(), s);
        if let Some(popup) = &self.popup {
            self.frame.background(list, bundle, styles, "@players");
            match popup {
                Popup::Menu(id) => {
                    let player = self.player(*id);
                    self.frame.label(
                        list,
                        bundle,
                        &player.name,
                        Bounds::new(p.x, p.y + p.height, p.width, 32.0 * s),
                    );
                    for (id, b, enabled) in self.buttons() {
                        if enabled {
                            self.frame.button(
                                list,
                                bundle,
                                styles,
                                id,
                                b,
                                match id {
                                    10 => "@player.ban",
                                    11 => "@player.kick",
                                    12 => "@player.trace",
                                    13 => "@player.team",
                                    14 => "@player.admin",
                                    20 => "@back",
                                    _ => unreachable!(),
                                },
                                true,
                            );
                        }
                    }
                }
                Popup::Confirm { player, key, .. } => {
                    self.frame.label(
                        list,
                        bundle,
                        &bundle.format(key, &[&self.player(*player).name]),
                        self.frame.center(400.0, 100.0),
                    );
                    self.frame.button(
                        list,
                        bundle,
                        styles,
                        20,
                        self.frame.footer(0, 2),
                        "@cancel",
                        true,
                    );
                    self.frame.button(
                        list,
                        bundle,
                        styles,
                        21,
                        self.frame.footer(1, 2),
                        "@ok",
                        true,
                    );
                }
                Popup::VoteKick { player, reason } => {
                    let b = self.frame.center(400.0, 54.0);
                    self.frame.label(
                        list,
                        bundle,
                        &bundle.format("votekick.reason.message", &[&self.player(*player).name]),
                        Bounds::new(b.x, b.y + b.height + 20.0 * s, b.width, 80.0 * s),
                    );
                    self.frame.field(list, b, reason, true, true);
                    self.frame.button(
                        list,
                        bundle,
                        styles,
                        20,
                        self.frame.footer(0, 2),
                        "@cancel",
                        true,
                    );
                    self.frame.button(
                        list,
                        bundle,
                        styles,
                        21,
                        self.frame.footer(1, 2),
                        "@ok",
                        true,
                    );
                }
                Popup::Teams(id) => {
                    for (button, b, _) in self.buttons() {
                        if button == 20 {
                            self.frame
                                .button(list, bundle, styles, button, b, "@back", true);
                        } else {
                            let team = &Team::base_teams()[button - 30];
                            list.color = team.color;
                            list.rect(b.x, b.y, b.width, b.height);
                            if team.id == self.player(*id).team {
                                list.color = WHITE;
                                list.text(
                                    "✓",
                                    [b.x + b.width / 2.0, b.y + b.height / 2.0],
                                    s,
                                    0.0,
                                    align::CENTER,
                                    FontKind::Default,
                                );
                            }
                        }
                    }
                }
            }
            list.reset();
            return;
        }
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
            list.color = team.color;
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
            list.color = player.color;
            list.text_wrapped(
                &player.name,
                [row.x + 60.0 * s, row.y + 46.0 * s],
                row.width - 145.0 * s,
                s,
                align::LEFT | align::TOP,
                FontKind::Outline,
            );
            list.color = rgba(0x6c6c6cff);
            list.rect(row.x, row.y - 4.0 * s, row.width, 1.0 * s);
            if player.admin && (player.local || !self.server) {
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code("admin").unwrap(),
                    [row.x + row.width - 70.0 * s, row.y + 25.0 * s],
                );
            }
            if self.can_manage(player) || self.can_vote(player) {
                self.frame.icon_button(
                    list,
                    styles,
                    101 + index * 2,
                    Bounds::new(row.x + row.width - 50.0 * s, row.y, 50.0 * s, 50.0 * s),
                    if self.can_manage(player) {
                        "menu"
                    } else {
                        "hammer"
                    },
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
        list.reset();
    }
}
