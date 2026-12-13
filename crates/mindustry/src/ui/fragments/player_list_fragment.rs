// Source: core/src/mindustry/ui/fragments/PlayerListFragment.java
use crate::{
    EntityId, TeamId,
    arc::{
        scene::ui::{
            scroll_pane::{DrawableMetrics, ScrollPane},
            text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
        },
        util::{Interval, strings::strip_colors},
    },
    core::Logic,
    entities::entity_pool::EntityHandle,
    game::Team,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    net::{Net, packets::AdminAction},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        menu_builder::{MenuAssetSource, PaneGesture, pane_bounds},
        styles::Drawable,
    },
};
use std::time::Instant;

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
    reference: EntityHandle,
    colored_name: String,
    admin: bool,
    local: bool,
    alive: bool,
    icon: TextureRegion,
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
    VoteKick(EntityId),
}
pub struct PlayerListFragment {
    pub shown: bool,
    pub mobile: bool,
    pub error: Option<String>,
    frame: DialogFrame,
    players: Vec<PlayerRow>,
    search: TextField,
    query: String,
    reason: TextField,
    scroll: ScrollPane,
    gesture: Option<PaneGesture>,
    scroll_focus: bool,
    row_count: usize,
    refresh: Interval,
    server: bool,
    local_admin: bool,
    local_team: TeamId,
    allow_team_switch: bool,
    fog_pvp: bool,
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
            search: TextField::default(),
            query: String::new(),
            reason: TextField::default(),
            scroll: ScrollPane {
                disable: [true, false],
                ..ScrollPane::default()
            },
            gesture: None,
            scroll_focus: false,
            row_count: 0,
            refresh: Interval::default(),
            server: false,
            local_admin: false,
            local_team: 0,
            allow_team_switch: false,
            fog_pvp: false,
            popup: None,
        }
    }
}
impl PlayerListFragment {
    pub(crate) fn has_popup(&self) -> bool {
        self.popup.is_some()
    }

    pub fn toggle(&mut self) {
        self.shown = !self.shown;
        self.frame.pressed = None;
        self.error = None;
        if !self.shown {
            self.gesture = None;
            self.scroll_focus = false;
            self.scroll.cancel();
            self.scroll.panning = false;
            self.popup = None;
            self.search = TextField::default();
            self.reason = TextField::default();
            self.query.clear();
            self.players.clear();
        }
    }

    // Groups.player is authoritative. The player store also owns detached players.
    pub fn sync(
        &mut self,
        logic: &Logic,
        local_id: EntityId,
        net: &Net,
        force: bool,
        mut icon: impl FnMut(EntityId) -> TextureRegion,
    ) {
        if !self.shown {
            return;
        }
        if !net.active() || !logic.state.is_game() {
            self.toggle();
            return;
        }
        if !self.refresh.get_first(20.0, logic.time.time)
            && !force && self.players.len() == logic.players.player_group.size()
        {
            return;
        }
        let local = logic.players.player(local_id);
        let state = &logic.state;
        let rules = state.rules.borrow();
        let pressed = self.pressed_player();
        let selected = self.popup.as_ref().map(|popup| {
            let id = match popup {
                Popup::Menu(id) | Popup::Teams(id) | Popup::VoteKick(id) => *id,
                Popup::Confirm { player, .. } => *player,
            };
            (id, self.player(id).reference.clone())
        });
        self.server = net.server();
        self.local_admin = local.admin;
        self.local_team = local.team;
        self.allow_team_switch = !state.is_campaign() && (rules.pvp || rules.infinite_resources);
        self.fog_pvp = rules.fog && rules.pvp;
        self.players = logic.players.iter_group()
            .map(|player| PlayerRow {
                id: player.id,
                reference: player.reference.clone(),
                name: player.name.clone().unwrap(),
                colored_name: player.colored_name(),
                team: player.team,
                admin: player.admin,
                local: player.reference == local.reference,
                alive: !player.dead(&logic.world, &logic.units),
                icon: icon(player.id),
                connected: player.reference == local.reference || !net.server() || net.connections.values()
                    .any(|connection| connection.player == Some(player.id)),
            })
            .collect();
        self.players.sort_by_key(|player| (player.team, !player.admin));
        self.layout_pane();
        // A row index can refer to a different player after a leave or team change.
        if pressed != self.pressed_player() {
            self.frame.pressed = None;
        }
        if let (Some((id, reference)), Some(popup)) = (selected, &self.popup) {
            let valid = self.players.iter()
                .find(|row| row.id == id && row.reference == reference && row.connected)
                .is_some_and(|row| match popup {
                    Popup::VoteKick(_) => self.can_vote(row),
                    Popup::Teams(_) => self.can_manage(row) && self.allow_team_switch,
                    Popup::Confirm { command: PlayerListCommand::SetAdmin { admin, .. }, .. } => {
                        self.server && !row.local && row.admin != *admin
                    }
                    Popup::Menu(_) | Popup::Confirm { .. } => self.can_manage(row),
                });
            if !valid {
                self.popup = None;
                self.frame.pressed = None;
                self.reason.set_focused(false);
            }
        }
    }
    fn pressed_player(&self) -> Option<(EntityHandle, bool)> {
        let id = self.frame.pressed?.checked_sub(100)?;
        let rows = self.visible();
        let row = rows.get(id / 2)?;
        Some((row.reference.clone(), self.can_manage(row)))
    }
    fn content_height(&self) -> f32 {
        (self.row_count.max(1) as f32 * 64.0 + 5.0) * self.frame.scale
    }
    fn layout_pane(&mut self) {
        self.row_count = self.visible().len();
        let p = self.pane();
        let height = self.content_height();
        self.scroll.layout(p.width, p.height, [p.width, height]);
        self.scroll.prepare_draw();
    }
    pub fn act(&mut self, delta_seconds: f32, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
        self.scroll_focus = self.has_scroll_focus(pointer);
        self.scroll.act(delta_seconds);
    }
    // ScrollPane requests focus on enter or touch down; leaving it alone does
    // not release the focus. Scene clears it when the list is hidden.
    pub fn has_scroll_focus(&self, [x, y]: [f32; 2]) -> bool {
        self.shown && self.popup.is_none() && (self.scroll_focus || self.pane().contains(x, y))
    }
    fn prepare_pane(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        let style = styles.get("defaultPane");
        let scale = self.frame.scale;
        let metric = |key: &str| {
            let Drawable::Atlas(name) = style.drawable(key).unwrap() else { unreachable!() };
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * scale,
                min_height: region.height * scale,
                ..DrawableMetrics::default()
            }
        };
        self.scroll.style.v_scroll = Some(metric("vScroll"));
        self.scroll.style.v_knob = Some(metric("vScrollKnob"));
        self.layout_pane();
    }
    fn pane_input(&mut self, event: &UiInput) -> bool {
        let p = self.pane();
        let [x, y] = self.frame.pointer;
        self.scroll_focus = self.has_scroll_focus([x, y]);
        match event {
            UiInput::Scroll { amount } if self.scroll_focus => {
                self.scroll.wheel(0.0, *amount)
            }
            UiInput::PointerDown if p.contains(x, y) => {
                if self.scroll.pointer_down(x - p.x, y - p.y, 0, true) {
                    self.frame.pressed = None;
                    return true;
                }
                if self.scroll.scroll[1] {
                    self.scroll.gesture_touch_down();
                    self.gesture = Some(PaneGesture::new(0, [x, y], 0, Instant::now()));
                }
                false
            }
            UiInput::PointerMoved { .. } => {
                if self.scroll.pointer_dragged(x - p.x, y - p.y, 0) {
                    return true;
                }
                if let Some(gesture) = &mut self.gesture {
                    if let Some([dx, dy]) = gesture.dragged(
                        [x, y], 0, Instant::now(), self.scroll.half_tap_square_size,
                    ) {
                        self.scroll.panning = true;
                        if self.scroll.pan(dx, dy) {
                            self.frame.pressed = None;
                        }
                    }
                }
                false
            }
            UiInput::PointerUp => {
                if let Some(mut gesture) = self.gesture.take() {
                    if gesture.up([x, y], 0, Instant::now(), &mut self.scroll) {
                        self.frame.pressed = None;
                    }
                }
                self.scroll.pointer_up(0)
            }
            _ => false,
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        if self.shown {
            self.layout_pane();
        }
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
            .filter(|player| self.query.is_empty()
                || strip_colors(&player.name.to_lowercase()).contains(&self.query))
            .take_while(|player| player.connected)
            .collect()
    }
    fn panel(&self) -> Bounds {
        let width = if self.mobile || self.row_count == 0 { 404.0 } else { 524.0 };
        let height = 200.0 * self.frame.scale + self.content_height();
        let w = (width * self.frame.scale + self.scroll.scroll_bar_width()).min(self.frame.width);
        let h = height.min(self.frame.height);
        Bounds::new((self.frame.width - w) / 2.0, (self.frame.height - h) / 2.0, w, h)
    }
    fn pane(&self) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        Bounds::new(
            p.x + 14.0 * s,
            p.y + 84.0 * s,
            p.width - 28.0 * s,
            p.height - 200.0 * s,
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
        let [dx, dy] = self.scroll.widget_position();
        let s = self.frame.scale;
        Bounds::new(
            p.x + dx + 13.0 * s,
            p.y + dy + self.scroll.widget_size[1] - (index + 1) as f32 * 64.0 * s,
            self.scroll.widget_size[0] - 26.0 * s,
            64.0 * s,
        )
    }
    fn icon_bounds(&self, row: Bounds) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(row.x + 5.0 * s, row.y + 10.0 * s, 50.0 * s, 50.0 * s)
    }
    fn icon_clickable(&self, player: &PlayerRow) -> bool {
        !(self.fog_pvp && player.team != self.local_team)
    }
    fn icon_hovered(&self, row: Bounds, player: &PlayerRow) -> bool {
        let [x, y] = self.frame.pointer;
        self.icon_clickable(player) && self.icon_bounds(row).contains(x, y)
            && pane_bounds(self.pane(), self.scroll.widget_area).contains(x, y)
    }
    pub fn hand_cursor(&self) -> bool {
        self.popup.is_none() && self.visible().into_iter().enumerate()
            .any(|(index, player)| self.icon_hovered(self.row(index), player))
    }
    fn menu_button(&self, index: usize, count: usize) -> Bounds {
        let p = self.frame.center(240.0, count as f32 * 61.0);
        let s = self.frame.scale;
        let step = p.height / count as f32;
        Bounds::new(
            p.x + 10.0 * s,
            p.y + p.height - (index + 1) as f32 * step,
            p.width - 20.0 * s,
            step - 6.0 * s,
        )
    }
    fn can_confirm(&self) -> bool {
        !matches!(self.popup, Some(Popup::VoteKick(_))) || !self.reason.text_utf16().is_empty()
    }
    fn enter(event: &UiInput) -> bool {
        matches!(event, UiInput::KeyEnter
            | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }))
    }
    pub fn needs_live_target(&self, event: &UiInput) -> bool {
        // Down selects the row the user actually saw. Recheck it before dispatch.
        matches!(event, UiInput::PointerUp) || (self.popup.is_some() && Self::enter(event))
    }
    fn panel_button(&self, index: usize) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        let w = (p.width - 48.0 * s) / 3.0;
        Bounds::new(
            p.x + 24.0 * s + index as f32 * w,
            p.y + 24.0 * s,
            w,
            50.0 * s,
        )
    }
    fn buttons(&self) -> Vec<(usize, Bounds, bool)> {
        let s = self.frame.scale;
        if let Some(popup) = &self.popup {
            return match popup {
                Popup::Menu(id) => {
                    let player = self.player(*id);
                    let mut actions = Vec::new();
                    if !player.local {
                        actions.extend([10, 11, 12]);
                    }
                    if self.allow_team_switch {
                        actions.push(13);
                    }
                    if self.server && !player.local {
                        actions.push(14);
                    }
                    actions.push(20);
                    let count = actions.len();
                    actions.into_iter().enumerate()
                        .map(|(index, action)| (action, self.menu_button(index, count), true))
                        .collect()
                }
                Popup::Confirm { .. } | Popup::VoteKick(_) => vec![
                    (20, self.frame.footer(0, 2), true),
                    (21, self.frame.footer(1, 2), self.can_confirm()),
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
        ];
        let p = pane_bounds(self.pane(), self.scroll.widget_area);
        for (index, player) in self.visible().into_iter().enumerate() {
            let row = self.row(index);
            let icon = self.icon_bounds(row);
            if icon.y + icon.height <= p.y || icon.y >= p.y + p.height {
                continue;
            }
            let y = icon.y.max(p.y);
            let h = (icon.y + icon.height).min(p.y + p.height) - y;
            buttons.push((
                100 + index * 2,
                Bounds::new(icon.x, y, icon.width, h),
                player.alive && self.icon_clickable(player),
            ));
            buttons.push((
                101 + index * 2,
                Bounds::new(row.x + row.width - 55.0 * s, y, 50.0 * s, h),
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
            20 => {
                self.reason.set_focused(false);
                self.popup = None;
            }
            21 => match self.popup.take().unwrap() {
                Popup::Confirm { command, .. } => return vec![command],
                Popup::VoteKick(player) => {
                    self.reason.set_focused(false);
                    return vec![PlayerListCommand::VoteKick {
                        player,
                        reason: self.reason.text().unwrap(),
                    }];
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
                let target = player.id;
                self.popup = Some(if self.can_manage(player) {
                    Popup::Menu(target)
                } else {
                    self.reason = TextField::default();
                    self.reason.max_length = 32; // UI.showTextInput(title, text, def, confirmed)
                    self.reason.set_focused(true);
                    Popup::VoteKick(target)
                });
            }
            _ => unreachable!(),
        }
        Vec::new()
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        let field = match self.popup {
            Some(Popup::VoteKick(_)) => &self.reason,
            None => &self.search,
            _ => return None,
        };
        (self.shown && field.focused()).then(|| field.instance_id())
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.search.cancel_native_repeat(id);
        self.reason.cancel_native_repeat(id);
    }
    fn prepare_field(
        &mut self, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let bounds = match self.popup {
            Some(Popup::VoteKick(_)) => self.frame.center(400.0, 50.0),
            None => self.search_bounds(),
            _ => return,
        };
        let field = if self.popup.is_none() {
            self.search.max_length = 40; // Vars.maxNameLength
            self.search.message_text = Some(bundle.resolve("@players.search").to_owned());
            &mut self.search
        } else {
            &mut self.reason
        };
        field.scale = self.frame.scale;
        field.mobile = self.mobile;
        field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, field.scale);
        field.set_bounds(bounds, metrics);
    }
    pub fn input(
        &mut self, event: UiInput, bundle: &Bundle, styles: &Styles,
        metrics: &impl TextMetrics, assets: &impl MenuAssetSource,
    ) -> Vec<UiAction> {
        self.prepare_field(bundle, styles, metrics, assets);
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
        }
        if Self::enter(&event) && matches!(self.popup, Some(Popup::Confirm { .. } | Popup::VoteKick(_))) {
            if !self.can_confirm() {
                return Vec::new();
            }
            return self.activate(21).into_iter().map(UiAction::PlayerListCommand).collect();
        }
        if !matches!(event, UiInput::KeyEscape)
            && matches!(self.popup, None | Some(Popup::VoteKick(_)))
        {
            let search = self.popup.is_none();
            let field = if search { &mut self.search } else { &mut self.reason };
            if matches!(event, UiInput::PointerDown) {
                let [x, y] = self.frame.pointer;
                field.input(&UiInput::PointerMoved { x, y }, metrics);
                if search && !field.bounds.contains(x, y) {
                    field.set_focused(false);
                }
            }
            let response = field.input(&event, metrics);
            if search && response.changed {
                self.query = field.text().unwrap().to_lowercase();
                self.layout_pane();
                self.frame.pressed = None;
            }
            if response.handled {
                return response.commands.into_iter().filter_map(|command| match command {
                    TextFieldCommand::Typed(_) | TextFieldCommand::TraverseFocus { .. } => None,
                    command => Some(UiAction::TextFieldCommand(command)),
                }).collect();
            }
        }
        if self.popup.is_none() && self.pane_input(&event) {
            return Vec::new();
        }
        match event {
            UiInput::PointerDown => self.frame.pressed = self.frame.hits(self.buttons()),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self.frame.hits(self.buttons()).filter(|id| Some(*id) == pressed) {
                    return self.activate(id).into_iter().map(UiAction::PlayerListCommand).collect();
                }
            }
            UiInput::KeyEscape => {
                if self.popup.take().is_none() {
                    self.toggle();
                } else {
                    self.reason.set_focused(false);
                    self.frame.pressed = None;
                }
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(
        &mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles,
        metrics: &impl TextMetrics, assets: &impl MenuAssetSource,
    ) {
        self.prepare_pane(styles, assets);
        self.prepare_field(bundle, styles, metrics, assets);
        let p = self.panel();
        let s = self.frame.scale;
        list.color = WHITE;
        list.nine_patch("button-trans", p.rect(), s);
        if let Some(popup) = &self.popup {
            let title = match popup {
                Popup::Menu(id) => self.player(*id).colored_name.clone(),
                Popup::Confirm { .. } => "@confirm".into(),
                Popup::VoteKick(_) => "@votekick.reason".into(),
                Popup::Teams(id) => format!("{}: {}", bundle.resolve("@player.team"), self.player(*id).name),
            };
            self.frame.background(list, bundle, styles, &title);
            match popup {
                Popup::Menu(id) => {
                    let player = self.player(*id);
                    for (id, bounds, _) in self.buttons() {
                        let label = match id {
                            10 => "@player.ban",
                            11 => "@player.kick",
                            12 => "@player.trace",
                            13 => "@player.team",
                            14 => "@player.admin",
                            20 => "@back",
                            _ => unreachable!(),
                        };
                        if id == 14 {
                            self.frame.checkbox(list, bundle, styles, bounds, label, player.admin, true);
                        } else {
                            self.frame.button(list, bundle, styles, id, bounds, label, true);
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
                Popup::VoteKick(player) => {
                    let b = self.reason.bounds;
                    self.frame.label(
                        list,
                        bundle,
                        &bundle.format("votekick.reason.message", &[&self.player(*player).name]),
                        Bounds::new(b.x, b.y + b.height + 20.0 * s, b.width, 80.0 * s),
                    );
                    self.reason.draw(list, metrics, 1.0);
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
                        self.can_confirm(),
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
        self.search.draw(list, metrics, 1.0);
        let pane = self.pane();
        let viewport = pane_bounds(pane, self.scroll.widget_area);
        list.push_clip(viewport.rect());
        let visible = self.visible();
        if visible.is_empty() {
            self.frame.label(list, bundle, "@players.notfound", viewport);
        }
        for (index, player) in visible.into_iter().enumerate() {
            let row = self.row(index);
            let icon = self.icon_bounds(row);
            list.color = WHITE;
            list.nine_patch("underline", row.rect(), s);
            let team = Team::get(player.team.into());
            list.color = team.color;
            if self.icon_hovered(row, player) {
                list.color.mul(1.3);
            }
            let stroke = 4.0 * s;
            let left = icon.x - stroke / 2.0;
            let bottom = icon.y - stroke / 2.0;
            list.rect(left, bottom, icon.width + stroke, stroke);
            list.rect(left, bottom + icon.height, icon.width + stroke, stroke);
            list.rect(left, bottom + stroke, stroke, icon.height - stroke);
            list.rect(left + icon.width, bottom + stroke, stroke, icon.height - stroke);
            list.color = WHITE;
            let fit = (34.0 * s / player.icon.width.max(player.icon.height)).min(1.0);
            list.sprite(
                &player.icon.name,
                icon.x + icon.width / 2.0,
                icon.y + icon.height / 2.0,
                player.icon.width * fit,
                player.icon.height * fit,
                0.0,
            );
            let badge = player.admin && (player.local || !self.server);
            let action = self.can_manage(player) || self.can_vote(player);
            let right = if action { 50.0 * s } else { 0.0 };
            let badge_width = if badge { 35.0 * s } else { 0.0 };
            let name_width = row.width - 80.0 * s - right - badge_width;
            let name_height = metrics.wrapped_height(&player.colored_name, FontKind::Outline, s, name_width);
            list.text_wrapped(
                &player.colored_name,
                [row.x + 65.0 * s, icon.y + (icon.height + name_height) / 2.0],
                name_width,
                s,
                align::LEFT | align::TOP,
                FontKind::Outline,
            );
            if badge {
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code("admin").unwrap(),
                    [row.x + row.width - right - 25.0 * s, icon.y + icon.height / 2.0],
                );
            }
            if action {
                self.frame.icon_button(
                    list,
                    styles,
                    101 + index * 2,
                    Bounds::new(row.x + row.width - 55.0 * s, icon.y, icon.width, icon.height),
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
        if self.scroll.scroll[1] {
            let style = styles.get("defaultPane");
            for (key, bounds) in [
                ("vScroll", self.scroll.v_scroll_bounds),
                ("vScrollKnob", self.scroll.v_knob_bounds),
            ] {
                style.drawable(key).unwrap().draw(
                    list, pane_bounds(pane, bounds), s, self.scroll.draw_alpha(),
                );
            }
        }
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
