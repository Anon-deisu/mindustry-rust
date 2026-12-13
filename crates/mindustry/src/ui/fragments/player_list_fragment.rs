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
#[derive(Default)]
struct PopupLayout {
    window: Bounds,
    title: String,
    title_y: f32,
    divider: Bounds,
    message: String,
    message_bounds: Bounds,
    content: Bounds,
    footer: Bounds,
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
    menu_scroll: ScrollPane,
    gesture: Option<PaneGesture>,
    scroll_focus: bool,
    row_count: usize,
    line_height: f32,
    refresh: Interval,
    server: bool,
    local_admin: bool,
    local_team: TeamId,
    allow_team_switch: bool,
    fog_pvp: bool,
    popup: Option<Popup>,
    dialog: PopupLayout,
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
            menu_scroll: ScrollPane::default(),
            gesture: None,
            scroll_focus: false,
            row_count: 0,
            line_height: 0.0,
            refresh: Interval::default(),
            server: false,
            local_admin: false,
            local_team: 0,
            allow_team_switch: false,
            fog_pvp: false,
            popup: None,
            dialog: PopupLayout::default(),
        }
    }
}
impl PlayerListFragment {
    pub(crate) fn has_popup(&self) -> bool {
        self.popup.is_some()
    }

    pub fn text_field_contains(&self, point: [f32; 2]) -> bool {
        let field = match self.popup {
            Some(Popup::VoteKick(_)) => &self.reason,
            None => &self.search,
            _ => return false,
        };
        field.bounds.contains(point[0], point[1])
    }
    pub fn clear_focus(&mut self, metrics: &impl TextMetrics) {
        let field = match self.popup {
            Some(Popup::VoteKick(_)) => &mut self.reason,
            None => &mut self.search,
            _ => return,
        };
        if field.focused() {
            field.input(&UiInput::TextField(TextFieldInput::NativeFocusLost), metrics);
            field.set_focused(false);
        }
    }
    pub fn clear_focus_if_outside(&mut self, point: [f32; 2], metrics: &impl TextMetrics) {
        if !self.text_field_contains(point) {
            self.clear_focus(metrics);
        }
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
                self.gesture = None;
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
        let s = self.frame.scale;
        if self.row_count == 0 {
            self.line_height.min(64.0 * s) + 11.0 * s
        } else {
            (self.row_count as f32 * 64.0 + 5.0) * s
        }
    }
    fn layout_pane(&mut self) {
        self.row_count = self.visible().len();
        let p = self.pane();
        let height = self.content_height();
        self.scroll.layout(p.width, p.height, [p.width, height]);
        // Changing the scrollbar also changes ScrollPane.getPrefWidth().
        let width = self.pane().width;
        if width != p.width {
            self.scroll.layout(width, p.height, [width, height]);
        }
        self.scroll.prepare_draw();
    }
    pub fn act(&mut self, delta_seconds: f32, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
        if self.popup.is_none() {
            self.scroll_focus = self.has_scroll_focus(pointer);
        }
        self.scroll.act(delta_seconds);
        if matches!(self.popup, Some(Popup::Menu(_))) {
            self.menu_scroll.act(delta_seconds);
        }
    }
    // ScrollPane requests focus on enter or touch down; leaving it alone does
    // not release the focus. Scene clears it when the list is hidden.
    pub fn has_scroll_focus(&self, [x, y]: [f32; 2]) -> bool {
        self.shown && (self.popup.is_some() || self.scroll_focus || self.pane().contains(x, y))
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
        let [x, y] = self.frame.pointer;
        let (p, pane, focused) = match self.popup {
            Some(Popup::Menu(_)) => (self.dialog.content, &mut self.menu_scroll, true),
            None => {
                self.scroll_focus = self.has_scroll_focus([x, y]);
                (self.pane(), &mut self.scroll, self.scroll_focus)
            }
            _ => return false,
        };
        match event {
            UiInput::Scroll { amount } if focused => {
                pane.wheel(0.0, *amount)
            }
            UiInput::PointerDown if p.contains(x, y) => {
                if pane.pointer_down(x - p.x, y - p.y, 0, true) {
                    self.frame.pressed = None;
                    return true;
                }
                if pane.scroll[1] {
                    pane.gesture_touch_down();
                    self.gesture = Some(PaneGesture::new(0, [x, y], 0, Instant::now()));
                }
                false
            }
            UiInput::PointerMoved { .. } => {
                if pane.pointer_dragged(x - p.x, y - p.y, 0) {
                    return true;
                }
                if let Some(gesture) = &mut self.gesture {
                    if let Some([dx, dy]) = gesture.dragged(
                        [x, y], 0, Instant::now(), pane.half_tap_square_size,
                    ) {
                        pane.panning = true;
                        if pane.pan(dx, dy) {
                            self.frame.pressed = None;
                        }
                    }
                }
                false
            }
            UiInput::PointerUp => {
                if let Some(mut gesture) = self.gesture.take() {
                    if gesture.up([x, y], 0, Instant::now(), pane) {
                        self.frame.pressed = None;
                    }
                }
                pane.pointer_up(0)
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
        let height = self.panel_chrome() + self.content_height();
        let w = (width * self.frame.scale + self.scroll.scroll_bar_width()).min(self.frame.width);
        let h = height.min(self.frame.height);
        Bounds::new((self.frame.width - w) / 2.0, (self.frame.height - h) / 2.0, w, h)
    }
    fn panel_chrome(&self) -> f32 {
        // 14px margins, 8px field padding and the 50px menu with 10px padding.
        114.0 * self.frame.scale + self.line_height + self.search.pref_height()
    }
    fn pane(&self) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        Bounds::new(
            p.x + 14.0 * s,
            p.y + 84.0 * s,
            p.width - 28.0 * s,
            (p.height - self.panel_chrome()).max(0.0),
        )
    }
    fn search_bounds(&self) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        Bounds::new(
            p.x + 22.0 * s,
            p.y + p.height - 22.0 * s - self.line_height - self.search.pref_height(),
            p.width - 44.0 * s,
            self.search.pref_height(),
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
        self.popup.is_none() && self.icon_clickable(player) && self.icon_bounds(row).contains(x, y)
            && pane_bounds(self.pane(), self.scroll.widget_area).contains(x, y)
    }
    pub fn hand_cursor(&self) -> bool {
        self.popup.is_none() && self.visible().into_iter().enumerate()
            .any(|(index, player)| self.icon_hovered(self.row(index), player))
    }
    fn menu_actions(&self, id: EntityId) -> Vec<usize> {
        let player = self.player(id);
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
        actions
    }
    fn menu_button(&self, index: usize) -> Bounds {
        let p = self.dialog.content;
        let [x, y] = self.menu_scroll.widget_position();
        let s = self.frame.scale;
        Bounds::new(
            p.x + x + (self.menu_scroll.widget_size[0] - 220.0 * s) / 2.0,
            p.y + y + self.menu_scroll.widget_size[1] - (index as f32 * 61.0 + 58.0) * s,
            220.0 * s,
            55.0 * s,
        )
    }
    fn dialog_button(&self, index: usize) -> Bounds {
        let b = self.dialog.footer;
        let pad = if matches!(self.popup, Some(Popup::VoteKick(_))) { 4.0 } else { 2.0 };
        let width = b.width / 2.0;
        let pad = pad * self.frame.scale;
        Bounds::new(b.x + width * index as f32 + pad, b.y, width - pad * 2.0, b.height)
    }
    fn can_confirm(&self) -> bool {
        !matches!(self.popup, Some(Popup::VoteKick(_))) || !self.reason.text_utf16().is_empty()
    }
    fn enter(event: &UiInput) -> bool {
        matches!(event, UiInput::KeyEnter | UiInput::KeyShiftEnter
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
                    let mut values = vec![(20, self.dialog.footer, true)];
                    let viewport = pane_bounds(self.dialog.content, self.menu_scroll.widget_area);
                    let [x, y] = self.frame.pointer;
                    if viewport.contains(x, y) {
                        values.extend(self.menu_actions(*id).into_iter().enumerate()
                            .map(|(index, action)| (action, self.menu_button(index), true)));
                    }
                    values
                }
                Popup::Confirm { .. } | Popup::VoteKick(_) => vec![
                    (20, self.dialog_button(0), true),
                    (21, self.dialog_button(1), self.can_confirm()),
                ],
                Popup::Teams(_) => {
                    let p = self.dialog.content;
                    let mut values = vec![(20, self.dialog.footer, true)];
                    for (index, _) in Team::base_teams().iter().enumerate() {
                        values.push((
                            30 + index,
                            Bounds::new(
                                p.x + ((index % 3) as f32 * 56.0 + 3.0) * s,
                                p.y + p.height - ((index / 3) as f32 * 56.0 + 53.0) * s,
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
                    self.menu_scroll = ScrollPane {
                        disable: [true, false],
                        ..ScrollPane::default()
                    };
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
    fn prepare_layout(
        &mut self, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let s = self.frame.scale;
        self.line_height = metrics.line_height(FontKind::Default, s);
        self.search.max_length = 40; // Vars.maxNameLength
        self.search.message_text = Some(bundle.resolve("@players.search").to_owned());
        self.search.scale = s;
        self.search.mobile = self.mobile;
        self.search.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        self.search.prepare(metrics);
        self.prepare_pane(styles, assets);
        self.search.set_bounds(self.search_bounds(), metrics);

        let Some(popup) = &self.popup else { return };
        let [left, right, top, bottom] = assets.drawable_padding("window-empty").map(|v| v * s);
        let max_width = self.frame.width - left - right - 12.0 * s;
        let max_height = self.frame.height - top - bottom;
        let mut layout = PopupLayout::default();
        let (content_width, content_height, footer_width, footer_height) = match popup {
            Popup::Menu(id) => {
                layout.title = self.player(*id).colored_name.clone();
                let height = self.menu_actions(*id).len() as f32 * 61.0 * s;
                self.menu_scroll.style = self.scroll.style;
                // The Back button stays outside the scrolling actions.
                let available = (max_height - self.line_height - 86.0 * s).max(0.0);
                let w = (226.0 * s).min(max_width);
                let h = height.min(available);
                self.menu_scroll.layout(w, h, [w, height]);
                let w = (w + self.menu_scroll.scroll_bar_width()).min(max_width);
                self.menu_scroll.layout(w, h, [w, height]);
                self.menu_scroll.prepare_draw();
                (w, h, 220.0 * s, 55.0 * s)
            }
            Popup::Teams(id) => {
                layout.title = format!("{}: {}", bundle.resolve("@player.team"), self.player(*id).name);
                let rows = Team::base_teams().len().div_ceil(3);
                (168.0 * s, rows as f32 * 56.0 * s, 210.0 * s, 64.0 * s)
            }
            Popup::Confirm { player, key, .. } => {
                layout.title = bundle.resolve("@confirm").to_owned();
                layout.message = bundle.format(key, &[&self.player(*player).name]);
                let width = if self.mobile { 400.0 } else { 500.0 };
                ((width * s).min(max_width), 0.0, 408.0 * s, 54.0 * s)
            }
            Popup::VoteKick(player) => {
                layout.title = bundle.resolve("@votekick.reason").to_owned();
                layout.message = bundle.format("votekick.reason.message", &[&self.player(*player).name]);
                ((400.0 * s).min(max_width), 50.0 * s, 256.0 * s, 54.0 * s)
            }
        };
        let message_height = if layout.message.is_empty() {
            0.0
        } else {
            metrics.wrapped_height(&layout.message, FontKind::Default, s, content_width) + 6.0 * s
        };
        let footer_width = footer_width.min(max_width);
        let menu = matches!(popup, Popup::Menu(_));
        let vote = matches!(popup, Popup::VoteKick(_));
        let mut title_width = metrics.width(&layout.title, FontKind::Default, s);
        // Dialog.title uses ellipsis. The menu replaces it with a content label.
        if !menu && title_width > max_width {
            let mut end = layout.title.len();
            while end > 0 && title_width > max_width {
                end = layout.title[..end].char_indices().next_back().unwrap().0;
                title_width = metrics.width(&format!("{}...", &layout.title[..end]), FontKind::Default, s);
            }
            layout.title.truncate(end);
            layout.title.push_str("...");
        }
        let width = content_width.max(footer_width).max(title_width.min(max_width));
        let height = self.line_height + message_height + content_height + footer_height + 31.0 * s;
        let cx = self.frame.width / 2.0;
        let y = (self.frame.height - height + bottom - top) / 2.0;
        layout.window = if menu {
            Bounds::new(0.0, 0.0, self.frame.width, self.frame.height)
        } else {
            Bounds::new(cx - width / 2.0 - left - 6.0 * s, y - bottom,
                width + left + right + 12.0 * s, height + top + bottom)
        };
        layout.title_y = y + height - self.line_height / 2.0;
        let divider_width = if vote { content_width } else { width };
        layout.divider = Bounds::new(
            cx - divider_width / 2.0, y + height - self.line_height - 7.0 * s,
            divider_width, if vote { 4.0 * s } else { 3.0 * s },
        );
        layout.footer = Bounds::new(cx - footer_width / 2.0, y + 6.0 * s, footer_width, footer_height);
        layout.content = Bounds::new(
            cx - content_width / 2.0, y + footer_height + 12.0 * s, content_width, content_height,
        );
        layout.message_bounds = Bounds::new(
            layout.content.x, layout.content.y + content_height, content_width, message_height,
        );
        if vote {
            self.reason.scale = s;
            self.reason.mobile = self.mobile;
            self.reason.style = self.search.style.clone();
            self.reason.set_bounds(layout.content, metrics);
        }
        self.dialog = layout;
    }
    pub fn input(
        &mut self, event: UiInput, bundle: &Bundle, styles: &Styles,
        metrics: &impl TextMetrics, assets: &impl MenuAssetSource,
    ) -> Vec<UiAction> {
        self.prepare_layout(bundle, styles, metrics, assets);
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
                if !field.bounds.contains(x, y) {
                    field.set_focused(false);
                }
            }
            let response = field.input(&event, metrics);
            if matches!(event, UiInput::TextField(TextFieldInput::NativeFocusLost)) {
                field.set_focused(false);
                return Vec::new();
            }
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
        if self.pane_input(&event) {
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
                    self.gesture = None;
                }
            }
            _ => {}
        }
        Vec::new()
    }
    fn draw_scrollbar(&self, list: &mut DrawList, styles: &Styles, bounds: Bounds, pane: &ScrollPane) {
        if pane.scroll[1] {
            let style = styles.get("defaultPane");
            for (key, rect) in [
                ("vScroll", pane.v_scroll_bounds),
                ("vScrollKnob", pane.v_knob_bounds),
            ] {
                style.drawable(key).unwrap().draw(
                    list, pane_bounds(bounds, rect), self.frame.scale, pane.draw_alpha(),
                );
            }
        }
    }
    fn popup_state(&self, id: usize, bounds: Bounds, checked: bool) -> &'static str {
        let [x, y] = self.frame.pointer;
        let over = bounds.contains(x, y);
        if over && self.frame.pressed == Some(id) {
            "down"
        } else if checked {
            "checked"
        } else if over {
            "over"
        } else {
            "up"
        }
    }
    fn draw_action(
        &self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, assets: &impl MenuAssetSource,
        id: usize, b: Bounds, checked: bool,
    ) {
        let (label, icon) = match id {
            10 => ("@player.ban", "hammer"),
            11 => ("@player.kick", "cancel"),
            12 => ("@player.trace", "zoom"),
            13 => ("@player.team", "redo"),
            14 => ("@player.admin", "admin"),
            20 if matches!(self.popup, Some(Popup::Confirm { .. })) => ("@cancel", "cancel"),
            20 => ("@back", "left"),
            21 => ("@ok", "ok"),
            _ => unreachable!(),
        };
        let s = self.frame.scale;
        let style = styles.get(if id == 14 { "togglet" } else { "defaultt" });
        style.drawable(self.popup_state(id, b, checked)).unwrap().draw(list, b, s, 1.0);
        let glyph = icon_code(icon).unwrap();
        let size = assets.glyph_min_size(glyph, FontKind::Icon);
        let [left, right, _, _] = assets.drawable_padding("button");
        let x = b.x + left * s;
        let y = b.y + b.height / 2.0;
        list.color = WHITE;
        crate::ui::icon_draw::centered(list, glyph, [x + size / 2.0, y]);
        let width = b.width - (left + right) * s - size;
        list.text_wrapped(bundle.resolve(label), [x + size + width / 2.0, y], width,
            s, align::CENTER, FontKind::Default);
    }
    fn draw_popup(
        &mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles,
        metrics: &impl TextMetrics, assets: &impl MenuAssetSource,
    ) {
        let popup = self.popup.as_ref().unwrap();
        let d = &self.dialog;
        let s = self.frame.scale;
        let style = styles.get("defaultDialog");
        let stage = Bounds::new(0.0, 0.0, self.frame.width, self.frame.height);
        style.drawable("stageBackground").unwrap().draw(list, stage, s, 1.0);
        style.drawable("background").unwrap().draw(list, d.window, s, 1.0);
        let accent = style.color("titleFontColor").unwrap();
        list.color = if matches!(popup, Popup::Menu(_)) { WHITE } else { accent };
        let x = self.frame.width / 2.0;
        if matches!(popup, Popup::VoteKick(_)) {
            list.text(&d.title, [d.divider.x, d.title_y], s, 0.0, align::LEFT, FontKind::Default);
        } else {
            list.text(&d.title, [x, d.title_y], s, 0.0, align::CENTER, FontKind::Default);
        }
        list.color = accent;
        list.rect(d.divider.x, d.divider.y, d.divider.width, d.divider.height);
        if !d.message.is_empty() {
            let b = d.message_bounds;
            list.color = WHITE;
            list.text_wrapped(&d.message, [x, b.y + b.height / 2.0], b.width,
                s, align::CENTER, FontKind::Default);
        }
        match popup {
            Popup::Menu(id) => {
                let viewport = pane_bounds(d.content, self.menu_scroll.widget_area);
                list.push_clip(viewport.rect());
                for (index, action) in self.menu_actions(*id).into_iter().enumerate() {
                    self.draw_action(list, bundle, styles, assets, action, self.menu_button(index),
                        action == 14 && self.player(*id).admin);
                }
                list.pop_clip();
                self.draw_scrollbar(list, styles, d.content, &self.menu_scroll);
                self.draw_action(list, bundle, styles, assets, 20, d.footer, false);
            }
            Popup::Teams(id) => {
                for (button, b, _) in self.buttons() {
                    if button == 20 {
                        self.draw_action(list, bundle, styles, assets, button, b, false);
                    } else {
                        let team = &Team::base_teams()[button - 30];
                        let state = self.popup_state(button, b, team.id == self.player(*id).team);
                        styles.get("clearNoneTogglei").drawable(state).unwrap().draw(list, b, s, 1.0);
                        list.color = team.color;
                        list.rect(b.x + 4.0 * s, b.y + 4.0 * s, b.width - 8.0 * s, b.height - 8.0 * s);
                    }
                }
            }
            Popup::Confirm { .. } => {
                self.draw_action(list, bundle, styles, assets, 20, self.dialog_button(0), false);
                self.draw_action(list, bundle, styles, assets, 21, self.dialog_button(1), false);
            }
            Popup::VoteKick(_) => {
                self.reason.draw(list, metrics, 1.0);
                self.frame.button(list, bundle, styles, 20, self.dialog_button(0), "@cancel", true);
                self.frame.button(list, bundle, styles, 21, self.dialog_button(1), "@ok", self.can_confirm());
            }
        }
    }
    pub fn draw(
        &mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles,
        metrics: &impl TextMetrics, assets: &impl MenuAssetSource,
    ) {
        self.prepare_layout(bundle, styles, metrics, assets);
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
            [p.x + p.width / 2.0, p.y + p.height - 14.0 * s - self.line_height / 2.0],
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
            list.color = WHITE;
            list.text(
                bundle.resolve("@players.notfound"),
                [viewport.x + 13.0 * s, viewport.y + viewport.height - self.line_height / 2.0],
                s, 0.0, align::LEFT, FontKind::Default,
            );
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
            // Image.visible hides drawing, while Table retains the cell and its padding.
            let badge_width = assets.glyph_min_size(icon_code("admin").unwrap(), FontKind::Icon) + 5.0 * s;
            let name_width = row.width - 80.0 * s - right - badge_width;
            list.text_wrapped(
                &player.colored_name,
                [row.x + 65.0 * s, icon.y + icon.height / 2.0],
                name_width,
                s,
                align::LEFT,
                FontKind::Outline,
            );
            if badge {
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code("admin").unwrap(),
                    [row.x + row.width - right - 7.5 * s - badge_width / 2.0, icon.y + icon.height / 2.0],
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
        self.draw_scrollbar(list, styles, pane, &self.scroll);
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
        if self.popup.is_some() {
            self.draw_popup(list, bundle, styles, metrics, assets);
        }
        list.reset();
    }
}
