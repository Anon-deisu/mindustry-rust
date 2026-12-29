// Source: core/src/mindustry/ui/dialogs/JoinDialog.java
// Source: core/src/mindustry/io/versions/LegacyIO.java
use super::{
    network_widgets::{DialogFields, DialogFrame, DialogTooltips},
    settings_menu_dialog::SettingsScroll,
};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::tooltip::TooltipTarget,
        settings::{SettingValue, Settings},
        util::{TaskQueue, TimerTask, strings::strip_colors},
    },
    core::Version,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    io::data::Reads,
    net::{Host, server_group::ServerGroup},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
    },
};
use serde::{Deserialize, Serialize};

/// JoinDialog.Server: only the persisted address, not a second network Host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedServer {
    pub ip: String,
    pub port: i32,
}
impl SavedServer {
    fn read_legacy(bytes: &[u8], servers: &mut Vec<Self>) -> std::io::Result<()> {
        let mut input = Reads::new(bytes);
        let length = input.read_i32()?;
        if length > 0 {
            input.read_utf()?; // Legacy element type name.
            for _ in 0..length {
                servers.push(Self {
                    ip: input.read_utf()?,
                    port: input.read_i32()?,
                });
            }
        }
        Ok(())
    }
    pub fn parse(text: &str) -> Self {
        let ipv6 = text.matches(':').count() > 1;
        let parts = if ipv6 {
            text.strip_prefix('[')
                .and_then(|address| address.split_once("]:"))
        } else {
            text.rsplit_once(':').filter(|(_, port)| !port.is_empty())
        };
        match parts {
            Some((ip, port)) => match port.parse() {
                Ok(port) => Self {
                    ip: ip.into(),
                    port,
                },
                // Upstream setIP keeps the complete user text on a malformed port.
                Err(_) => Self {
                    ip: text.into(),
                    port: 6567,
                },
            },
            None => Self {
                ip: text.into(),
                port: 6567,
            },
        }
    }
    pub fn display_ip(&self) -> String {
        if self.port == 6567 {
            self.ip.clone()
        } else if self.ip.matches(':').count() > 1 {
            format!("[{}]:{}", self.ip, self.port)
        } else {
            format!("{}:{}", self.ip, self.port)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinHost {
    Local(usize),
    Saved(usize),
    Community(usize, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinCommand {
    Name(String),
    ChooseColor,
    AddressDraft(String),
    SaveServers(Vec<SavedServer>),
    Setting {
        key: String,
        value: bool,
    },
    Discover {
        generation: u64,
    },
    Ping {
        generation: u64,
        index: usize,
        ip: String,
        port: i32,
    },
    RefreshCommunity {
        generation: u64,
    },
    /// Fired before connecting to a discovered host, matching JoinDialog's
    /// ClientPreConnectEvent hook. The native owner dispatches this command.
    PreConnect {
        source: JoinHost,
        host: Host,
    },
    Connect {
        ip: String,
        port: i32,
    },
    CancelConnect,
}

struct RemoteServer {
    address: SavedServer,
    host: Option<Host>,
    refreshing: bool,
    failed: bool,
}
impl RemoteServer {
    fn new(address: SavedServer) -> Self {
        Self {
            address,
            host: None,
            refreshing: false,
            failed: false,
        }
    }
    fn ping(&mut self, generation: u64, index: usize) -> JoinCommand {
        self.refreshing = true;
        self.failed = false;
        JoinCommand::Ping {
            generation,
            index,
            ip: self.address.ip.clone(),
            port: self.address.port,
        }
    }
}
struct CommunityGroup {
    group: ServerGroup,
    hidden: bool,
    favorite: bool,
    sort_count: i32,
    hosts: Vec<Host>,
}
const FAVORITE_COUNT_OFFSET: i32 = 9_999_999;
enum Popup {
    Address { index: Option<usize>, value: String },
    Delete(usize),
    Disclaimer { address: SavedServer, version: i32 },
    Info(String),
}
enum RowKind {
    Section(usize),
    Local(usize),
    Remote(usize),
    Group(usize),
    Community(usize, usize),
    Message(String),
    Search,
}
struct Row {
    bounds: Bounds,
    kind: RowKind,
}

pub struct JoinDialog {
    pub shown: bool,
    pub mobile: bool,
    pub steam: bool,
    pub name: String,
    pub color: Color,
    pub network_active: bool,
    pub connecting: bool,
    pub discovery_running: bool,
    pub community_enabled: bool,
    pub default_servers: Vec<ServerGroup>,
    pub force_be_servers: bool,
    pub last_address: Option<SavedServer>,
    pub error: Option<String>,
    pub generation: u64,
    frame: DialogFrame,
    version: Version,
    remote: Vec<RemoteServer>,
    remote_generation: u64,
    local: Vec<Host>,
    groups: Vec<CommunityGroup>,
    group_order: Vec<usize>,
    collapsed: [bool; 3],
    sort_ping: bool,
    show_hidden: bool,
    search: String,
    search_query: String,
    time: f32,
    refresh_on_resize: bool,
    scroll: SettingsScroll,
    fields: DialogFields<3>,
    tooltips: DialogTooltips,
    popup: Option<Popup>,
    address_draft: String,
    reconnect_generation: u64,
    reconnect_timer: Option<TimerTask>,
}
impl Default for JoinDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            steam: false,
            name: String::new(),
            color: Color::WHITE,
            network_active: false,
            connecting: false,
            discovery_running: false,
            community_enabled: true,
            default_servers: Vec::new(),
            force_be_servers: false,
            last_address: None,
            error: None,
            generation: 0,
            frame: DialogFrame::default(),
            version: Version::custom(),
            remote: Vec::new(),
            remote_generation: 0,
            local: Vec::new(),
            groups: Vec::new(),
            group_order: Vec::new(),
            collapsed: [false; 3],
            sort_ping: true,
            show_hidden: false,
            search: String::new(),
            search_query: String::new(),
            time: 0.0,
            refresh_on_resize: false,
            scroll: SettingsScroll::default(),
            fields: DialogFields::new([40, 0, 100]),
            tooltips: DialogTooltips::default(),
            popup: None,
            address_draft: String::new(),
            reconnect_generation: 0,
            reconnect_timer: None,
        }
    }
}
impl JoinDialog {
    pub(crate) fn address_dialog_shown(&self) -> bool {
        matches!(self.popup, Some(Popup::Address { .. }))
    }

    pub fn parse_server_string(text: &str) -> Result<Vec<ServerGroup>, Box<dyn std::error::Error>> {
        use serde_json::Value;

        fn as_string(value: &Value) -> Result<String, &'static str> {
            match value {
                Value::String(text) => Ok(text.clone()),
                Value::Number(number) => Ok(number.to_string()),
                _ => Err("Not a string"),
            }
        }

        let catalog = crate::io::json_reader::parse_hjson(text)?;
        let mut groups = Vec::new();
        for entry in catalog.as_array().ok_or("Community server catalog must be an array")? {
            let entry = entry.as_object().ok_or("Server group must be an object")?;
            let name = match entry.get("name") {
                Some(Value::Null) | None => String::new(),
                Some(value) => as_string(value)?,
            };
            let prioritized = match entry.get("prioritized") {
                None => false,
                Some(Value::Bool(flag)) => *flag,
                Some(Value::String(flag)) => flag.eq_ignore_ascii_case("true"),
                _ => return Err("Server group priority must be a boolean".into()),
            };
            let addresses = match entry.get("addresses").or_else(|| entry.get("address")) {
                Some(Value::Array(values)) => values.iter().map(as_string).collect::<Result<_, _>>()?,
                Some(_) if entry.contains_key("addresses") => {
                    return Err("Server group addresses must be an array".into());
                }
                Some(Value::Null) | None => vec!["<invalid>".into()],
                Some(address) => vec![as_string(address)?],
            };
            groups.push(ServerGroup::new(name, addresses, prioritized));
        }
        let mut random = crate::arc::math::Rand::default();
        for index in (1..groups.len()).rev() {
            groups.swap(index, random.next_int_bound(index as i32 + 1) as usize);
        }
        Ok(groups)
    }

    fn section_key(&self, section: usize) -> &'static str {
        match section {
            0 if self.steam => "@servers.local.steam",
            0 => "@servers.local",
            1 => "@servers.remote",
            2 => "@servers.global",
            _ => unreachable!(),
        }
    }
    pub fn load(&mut self, settings: &mut Settings, version: &Version) -> std::io::Result<()> {
        self.name = settings.get_string_or("name", "").into();
        self.color = Color::rgba8888(settings.get_int_or("color-0", -1) as u32);
        self.version = version.clone();
        self.steam = version.is_steam;
        self.address_draft = settings.get_string_or("ip", "").into();
        self.sort_ping = settings.get_bool_or("sort-servers-ping", true);
        self.community_enabled = settings.get_bool_or("communityservers", true);
        for index in 0..self.collapsed.len() {
            let key = self.section_key(index);
            self.collapsed[index] = settings.get_bool_or(&format!("collapsed-{key}"), false);
        }
        let saved = if let Some(bytes) = settings.get_bytes("server-list") {
            let mut saved = Vec::new();
            if let Err(error) = SavedServer::read_legacy(bytes, &mut saved) {
                crate::arc::util::log::error!("Failed to read legacy server list: {error}");
            }
            // The native dialog reloads settings each time it opens.
            settings.put_json("servers", &saved)?;
            settings.remove("server-list");
            saved
        } else {
            settings.get_json("servers", Vec::new)
        };
        self.remote = saved.into_iter().map(RemoteServer::new).collect();
        Ok(())
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.scroll = SettingsScroll::default();
        self.fields = DialogFields::new([40, 0, 100]);
        self.search.clone_from(&self.search_query);
        self.error = None;
    }
    pub fn show_info_once(&mut self, settings: &mut Settings) {
        if !self.steam && !settings.get_bool_or("joininfo", false) {
            settings.put("joininfo", SettingValue::Bool(true));
            self.popup = Some(Popup::Info("@join.info".into()));
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        let columns = self.columns();
        self.frame.resize(width, height, scale);
        self.scroll.release();
        if self.shown && (width.min(height) * 0.9 < 500.0 * scale || columns != self.columns()) {
            self.refresh_on_resize = true;
        }
    }
    pub fn refresh(&mut self) -> Vec<JoinCommand> {
        self.refresh_on_resize = false;
        self.generation += 1;
        let mut commands = self.refresh_local();
        commands.extend(self.refresh_remote(false));
        if self.community_enabled {
            commands.push(self.refresh_community());
        }
        commands
    }
    fn refresh_remote(&mut self, reuse_hosts: bool) -> Vec<JoinCommand> {
        // Saved pings are indexed. Editing or moving a server invalidates just
        // these indices, not the discovery scan or community callbacks.
        self.remote_generation += 1;
        let mut commands = Vec::new();
        for (index, server) in self.remote.iter_mut().enumerate() {
            if reuse_hosts && server.host.is_some() {
                server.refreshing = false;
                server.failed = false;
            } else {
                commands.push(server.ping(self.remote_generation, index));
            }
        }
        commands
    }
    fn save_remote(&mut self, reuse_hosts: bool) -> Vec<JoinCommand> {
        let mut commands = vec![JoinCommand::SaveServers(self.saved_servers())];
        commands.extend(self.refresh_remote(reuse_hosts));
        commands
    }
    fn refresh_community(&mut self) -> JoinCommand {
        self.groups.clear();
        self.group_order.clear();
        self.tooltips = DialogTooltips::default();
        JoinCommand::RefreshCommunity {
            generation: self.generation,
        }
    }
    fn update_search(&mut self) {
        self.search_query = self
            .search
            .split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
    }
    pub fn add_local_host(&mut self, generation: u64, host: Host) {
        if generation != self.generation {
            return;
        }
        self.local.push(host);
    }
    pub fn refresh_local(&mut self) -> Vec<JoinCommand> {
        self.local.clear();
        self.discovery_running = true;
        self.error = None;
        vec![JoinCommand::Discover {
            generation: self.generation,
        }]
    }
    pub fn finish_discovery(&mut self, generation: u64, result: Result<(), String>) {
        if generation != self.generation {
            return;
        }
        self.discovery_running = false;
        if let Err(message) = result {
            self.error = Some(message);
        }
    }
    pub fn ping_result(&mut self, generation: u64, index: usize, result: Result<Host, String>) {
        if generation != self.remote_generation {
            return;
        }
        let server = &mut self.remote[index];
        server.refreshing = false;
        server.failed = result.is_err();
        if let Ok(host) = result {
            server.host = Some(host);
        }
    }
    pub fn set_community_groups(
        &mut self,
        groups: Vec<ServerGroup>,
        settings: &Settings,
    ) -> Vec<(usize, SavedServer)> {
        self.groups = groups
            .into_iter()
            .map(|group| {
                let favorite = settings.get_bool_or(&format!("{}-favorite", group.key()), false);
                CommunityGroup {
                    hidden: settings.get_bool_or(&format!("{}-hidden", group.key()), false),
                    favorite,
                    sort_count: if favorite { FAVORITE_COUNT_OFFSET } else { 0 },
                    group,
                    hosts: Vec::new(),
                }
            })
            .collect();
        // JoinDialog reserves prioritized/favorite headers in half-rotated
        // catalog order; ordinary groups take their first matching reply's slot.
        self.group_order.clear();
        let mut servers = Vec::new();
        let count = self.groups.len();
        for index in (count / 2..count).chain(0..count / 2) {
            let group = &self.groups[index];
            if group.hidden && !self.show_hidden {
                continue;
            }
            if group.group.prioritized || group.favorite {
                self.group_order.push(index);
            }
            for address in &group.group.addresses {
                servers.push((index, SavedServer::parse(address)));
            }
        }
        servers
    }
    pub fn add_community_host(&mut self, generation: u64, index: usize, host: Host) {
        if generation != self.generation {
            return;
        }
        let group = &self.groups[index];
        if (group.hidden && !self.show_hidden) || !self.matches(group, &host) {
            return;
        }
        if group.hosts.is_empty() && !self.group_order.contains(&index) {
            self.group_order.push(index);
        }
        let group = &mut self.groups[index];
        let mut sort = false;
        if !self.sort_ping && !strip_colors(&host.name).to_lowercase().contains("hub") {
            let count = if group.sort_count >= FAVORITE_COUNT_OFFSET {
                host.players.wrapping_add(FAVORITE_COUNT_OFFSET)
            } else {
                host.players
            };
            sort = count > group.sort_count;
            group.sort_count = group.sort_count.max(count);
        }
        group.hosts.push(host);
        if sort {
            self.group_order
                .sort_by_key(|&i| std::cmp::Reverse(self.groups[i].sort_count));
        }
    }
    /// Source Timer.schedule(1, 1): probe once per second until a real reply.
    pub fn reconnect<T>(
        &mut self,
        tasks: &TaskQueue<T>,
        ping: impl FnOnce(u64, SavedServer) -> T,
    ) -> Option<TimerTask> {
        let address = self.last_address.clone().filter(|a| !a.ip.is_empty())?;
        self.cancel_reconnect_timer();
        self.connecting = true;
        self.error = None;
        let task = tasks.timer().schedule_repeating(
            ping(self.reconnect_generation, address),
            1.0,
            1.0,
            -1,
        );
        self.reconnect_timer = Some(task.clone());
        Some(task)
    }
    pub fn reconnecting(&self) -> bool {
        self.reconnect_timer.is_some()
    }
    pub fn update(&mut self, delta_ticks: f32) -> Vec<JoinCommand> {
        self.time += delta_ticks;
        if self.shown && self.refresh_on_resize && !self.connecting {
            self.scroll = SettingsScroll::default();
            self.search.clone_from(&self.search_query);
            return self.refresh();
        }
        Vec::new()
    }
    pub fn reconnect_ping_result(
        &mut self,
        generation: u64,
        result: Result<Host, String>,
        bundle: &Bundle,
    ) -> Vec<JoinCommand> {
        if generation != self.reconnect_generation
            || !self
                .reconnect_timer
                .as_ref()
                .is_some_and(TimerTask::is_scheduled)
        {
            return Vec::new();
        }
        // The original error callback keeps polling; it does not report a connection.
        if result.is_err() {
            return Vec::new();
        }
        self.cancel_reconnect_timer();
        self.connecting = false;
        self.connect(self.last_address.clone().unwrap(), None, bundle)
    }
    fn cancel_reconnect_timer(&mut self) {
        if let Some(task) = self.reconnect_timer.take() {
            task.cancel();
        }
        self.reconnect_generation += 1;
    }
    /// Only call after the real connection callback. TCP registration is not a world ACK.
    pub fn connected(&mut self) {
        self.cancel_reconnect_timer();
        self.connecting = false;
        self.shown = false;
        self.popup = None;
    }
    pub fn connection_failed(&mut self, message: String) {
        self.cancel_reconnect_timer();
        self.connecting = false;
        self.error = Some(message);
    }
    pub fn connection_cancelled(&mut self) {
        self.cancel_reconnect_timer();
        self.connecting = false;
    }
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }
    pub fn saved_servers(&self) -> Vec<SavedServer> {
        self.remote
            .iter()
            .map(|server| server.address.clone())
            .collect()
    }
    fn target_width(&self) -> f32 {
        (self.frame.width * 0.9).min(550.0 * self.frame.scale)
    }
    fn columns(&self) -> usize {
        ((self.frame.width * 0.9 / self.target_width()) as usize).clamp(1, 4)
    }
    fn pane(&self) -> Bounds {
        let width = (self.target_width() + 5.0 * self.frame.scale) * self.columns() as f32;
        Bounds::new(
            (self.frame.width - width) / 2.0,
            84.0 * self.frame.scale,
            width,
            self.frame.height - 230.0 * self.frame.scale,
        )
    }
    fn scroll_pane(&self) -> Bounds {
        let p = self.pane();
        let margin = 16.5 * self.frame.scale;
        Bounds::new(p.x - margin, p.y, p.width + 2.0 * margin, p.height)
    }
    fn name_field(&self) -> Bounds {
        let width = self.target_width();
        Bounds::new(
            (self.frame.width - width) / 2.0 + 64.0 * self.frame.scale,
            self.frame.height - 130.0 * self.frame.scale,
            width - 130.0 * self.frame.scale,
            54.0 * self.frame.scale,
        )
    }
    fn color_button(&self) -> Bounds {
        let b = self.name_field();
        Bounds::new(
            b.x + b.width + 8.0 * self.frame.scale,
            b.y,
            54.0 * self.frame.scale,
            54.0 * self.frame.scale,
        )
    }
    fn help_button(&self) -> Bounds {
        Bounds::new(
            self.frame.width - 68.0 * self.frame.scale,
            8.0 * self.frame.scale,
            60.0 * self.frame.scale,
            64.0 * self.frame.scale,
        )
    }
    fn address_field(&self) -> Bounds {
        let b = self.frame.center(430.0, 54.0);
        let label = 110.0 * self.frame.scale;
        Bounds::new(b.x + label, b.y, b.width - label, b.height)
    }
    fn search_controls(&self, b: Bounds) -> (Bounds, Bounds) {
        let s = self.frame.scale;
        (
            Bounds::new(b.x + 100.0 * s, b.y, b.width - 162.0 * s, b.height),
            Bounds::new(b.x + b.width - 54.0 * s, b.y, 54.0 * s, b.height),
        )
    }
    fn community_add_button(&self, b: Bounds) -> Bounds {
        let size = 45.0 * self.frame.scale;
        Bounds::new(b.x + b.width - size, b.y + b.height - size, size, size)
    }
    fn matches(&self, group: &CommunityGroup, host: &Host) -> bool {
        self.search_query.is_empty()
            || group.group.name.to_lowercase().contains(&self.search_query)
            || [
                host.name.as_str(),
                host.description.as_str(),
                host.map_name.as_str(),
                host.mode_name.as_deref().unwrap_or(""),
            ]
            .into_iter()
            .any(|text| {
                strip_colors(text)
                    .to_lowercase()
                    .contains(&self.search_query)
            })
    }
    fn rows(&self) -> (Vec<Row>, f32) {
        let p = self.pane();
        let s = self.frame.scale;
        let mut y = p.y + p.height;
        let mut rows = Vec::new();
        let columns = self.columns();
        let width = self.target_width() + 5.0 * s;
        for section in 0..if self.community_enabled { 3 } else { 2 } {
            y -= 56.0 * s;
            rows.push(Row {
                bounds: Bounds::new(p.x, y, p.width, 52.0 * s),
                kind: RowKind::Section(section),
            });
            if section == 2 {
                y -= 64.0 * s;
                rows.push(Row {
                    bounds: Bounds::new(p.x, y, p.width, 54.0 * s),
                    kind: RowKind::Search,
                });
            }
            if self.collapsed[section] {
                continue;
            }
            if section == 0 || section == 1 {
                let count = if section == 0 {
                    self.local.len()
                } else {
                    self.remote.len()
                };
                if section == 0 && count == 0 {
                    y -= 66.0 * s;
                    rows.push(Row {
                        bounds: Bounds::new(p.x, y, p.width, 62.0 * s),
                        kind: RowKind::Message(
                            if self.discovery_running {
                                "@hosts.discovering.any"
                            } else {
                                "@hosts.none"
                            }
                            .into(),
                        ),
                    });
                }
                for index in 0..count {
                    if index % columns == 0 {
                        y -= 212.0 * s;
                    }
                    rows.push(Row {
                        bounds: Bounds::new(
                            p.x + (index % columns) as f32 * width,
                            y,
                            width - 6.0 * s,
                            206.0 * s,
                        ),
                        kind: if section == 0 {
                            RowKind::Local(index)
                        } else {
                            RowKind::Remote(index)
                        },
                    });
                }
            } else {
                for &group_index in &self.group_order {
                    let group = &self.groups[group_index];
                    if (group.hidden && !self.show_hidden)
                        || (group.group.prioritized && group.hosts.is_empty())
                    {
                        continue;
                    }
                    y -= 46.0 * s;
                    rows.push(Row {
                        bounds: Bounds::new(p.x, y, p.width, 42.0 * s),
                        kind: RowKind::Group(group_index),
                    });
                    for host_index in 0..group.hosts.len() {
                        if host_index % columns == 0 {
                            y -= 214.0 * s;
                        }
                        rows.push(Row {
                            bounds: Bounds::new(
                                p.x + (host_index % columns) as f32 * width,
                                y,
                                width - 6.0 * s,
                                207.0 * s,
                            ),
                            kind: RowKind::Community(group_index, host_index),
                        });
                    }
                }
            }
        }
        let height = p.y + p.height - y;
        let scroll = self.scroll.offset(p, height);
        for row in &mut rows {
            row.bounds.y += scroll;
            if height > p.height {
                row.bounds.x -= SettingsScroll::WIDTH * s / 2.0;
            }
        }
        (rows, height)
    }
    fn buttons(&self) -> Vec<(usize, Bounds, bool)> {
        if let Some(popup) = &self.popup {
            return match popup {
                Popup::Info(_) => vec![(20, self.frame.footer(0, 1), true)],
                Popup::Address { value, .. } => vec![
                    (20, self.frame.footer(0, 2), true),
                    (
                        21,
                        self.frame.footer(1, 2),
                        !value.is_empty() && !self.network_active,
                    ),
                    (22, self.address_field(), true),
                ],
                Popup::Delete(_) | Popup::Disclaimer { .. } => vec![
                    (20, self.frame.footer(0, 2), true),
                    (21, self.frame.footer(1, 2), true),
                ],
            };
        }
        if self.connecting {
            return vec![(5, self.frame.footer(0, 1), true)];
        }
        let mut buttons = vec![
            (0, self.frame.footer(0, 2), true),
            (3, self.frame.footer(1, 2), !self.network_active),
            (1, self.name_field(), true),
            (2, self.color_button(), true),
        ];
        if !self.steam && !self.mobile {
            buttons.push((6, self.help_button(), true));
        }
        let p = self.pane();
        let s = self.frame.scale;
        for row in self.rows().0 {
            let b = row.bounds;
            if b.y + b.height <= p.y || b.y >= p.y + p.height {
                continue;
            }
            let clip = |b: Bounds| {
                Bounds::new(
                    b.x,
                    b.y.max(p.y),
                    b.width,
                    (b.y + b.height).min(p.y + p.height) - b.y.max(p.y),
                )
            };
            match row.kind {
                RowKind::Section(section) => {
                    buttons.push((
                        10 + section,
                        clip(Bounds::new(
                            b.x + b.width - 40.0 * s,
                            b.y,
                            40.0 * s,
                            b.height,
                        )),
                        true,
                    ));
                    if section == 2 {
                        buttons.push((
                            13,
                            clip(Bounds::new(
                                b.x + b.width - 130.0 * s,
                                b.y,
                                40.0 * s,
                                b.height,
                            )),
                            true,
                        ));
                        buttons.push((
                            14,
                            clip(Bounds::new(
                                b.x + b.width - 85.0 * s,
                                b.y,
                                40.0 * s,
                                b.height,
                            )),
                            true,
                        ));
                    }
                }
                RowKind::Local(index) => {
                    buttons.push((100_000 + index, clip(b), !self.network_active))
                }
                RowKind::Remote(index) => {
                    // Disabled move controls are still children, never join targets.
                    let mut card = b;
                    card.height -= 36.0 * s;
                    let header = Bounds::new(b.x, b.y + card.height, b.width - 170.0 * s, 36.0 * s);
                    buttons.push((1000 + index * 8, clip(card), !self.network_active));
                    buttons.push((1000 + index * 8, clip(header), !self.network_active));
                    for operation in 1..=5 {
                        buttons.push((
                            1000 + index * 8 + operation,
                            clip(Bounds::new(
                                b.x + b.width - (6 - operation) as f32 * 34.0 * s,
                                b.y + b.height - 36.0 * s,
                                34.0 * s,
                                36.0 * s,
                            )),
                            (operation != 1 || index > 0)
                                && (operation != 2 || index + 1 < self.remote.len()),
                        ));
                    }
                }
                RowKind::Search => {
                    let (field, button) = self.search_controls(b);
                    buttons.push((15, clip(field), true));
                    buttons.push((16, clip(button), true));
                }
                RowKind::Group(group) => {
                    buttons.push((
                        200_000 + group * 2,
                        clip(Bounds::new(
                            b.x + b.width - 90.0 * s,
                            b.y,
                            40.0 * s,
                            b.height,
                        )),
                        true,
                    ));
                    buttons.push((
                        200_001 + group * 2,
                        clip(Bounds::new(
                            b.x + b.width - 45.0 * s,
                            b.y,
                            40.0 * s,
                            b.height,
                        )),
                        true,
                    ));
                }
                RowKind::Community(group, host) => {
                    let id = 1_000_000 + 2 * (group * 10_000 + host);
                    buttons.push((id, clip(b), !self.network_active));
                    buttons.push((id + 1, clip(self.community_add_button(b)), true));
                }
                RowKind::Message(message) => {
                    if message == "@hosts.none" {
                        buttons.push((
                            4,
                            clip(Bounds::new(
                                b.x + b.width - 70.0 * s,
                                b.y,
                                70.0 * s,
                                b.height,
                            )),
                            true,
                        ));
                    }
                }
            }
        }
        buttons.reverse(); // Children intercept the parent card/section click.
        buttons
    }
    fn connect(
        &mut self,
        address: SavedServer,
        version: Option<i32>,
        bundle: &Bundle,
    ) -> Vec<JoinCommand> {
        if let Some(version) = version.filter(|version| {
            *version != self.version.build && *version != -1 && self.version.build != -1
        }) {
            let reason = if version > self.version.build {
                "@server.kicked.clientOutdated"
            } else {
                "@server.kicked.serverOutdated"
            };
            self.popup = Some(Popup::Info(format!(
                "[scarlet]{}\n[]{}",
                bundle.resolve(reason),
                bundle.format(
                    "server.versions",
                    &[&self.version.build.to_string(), &version.to_string()]
                )
            )));
            return Vec::new();
        }
        if self.name.trim().is_empty() {
            self.popup = Some(Popup::Info("@noname".into()));
            return Vec::new();
        }
        self.last_address = Some(address.clone());
        self.connecting = true;
        self.error = None;
        vec![JoinCommand::Connect {
            ip: address.ip,
            port: address.port,
        }]
    }
    /// ClientPreConnectEvent runs synchronously before the disclaimer and safeConnect.
    /// The host on the card also retains listener changes if the user goes back.
    pub fn finish_pre_connect(
        &mut self,
        source: JoinHost,
        host: Host,
        settings: &Settings,
        bundle: &Bundle,
    ) -> Vec<JoinCommand> {
        let address = SavedServer {
            ip: host.address.clone(),
            port: host.port,
        };
        let version = host.version;
        match source {
            JoinHost::Local(index) => self.local[index] = host,
            JoinHost::Saved(index) => self.remote[index].host = Some(host),
            JoinHost::Community(group, index) => {
                self.groups[group].hosts[index] = host;
                if !settings.get_bool_or("server-disclaimer", false) {
                    self.popup = Some(Popup::Disclaimer { address, version });
                    return Vec::new();
                }
            }
        }
        self.connect(address, Some(version), bundle)
    }
    pub fn connect_to(&mut self, ip: String, port: i32, bundle: &Bundle) -> Vec<JoinCommand> {
        self.connect(SavedServer { ip, port }, None, bundle)
    }
    fn accept_popup(&mut self, bundle: &Bundle) -> Vec<JoinCommand> {
        let popup = self.popup.take().unwrap();
        match popup {
            Popup::Address { index, value } => {
                let server = RemoteServer::new(SavedServer::parse(&value));
                match index {
                    Some(index) => self.remote[index] = server,
                    None => self.remote.push(server),
                }
            }
            Popup::Delete(index) => {
                self.remote.remove(index);
            }
            Popup::Disclaimer { address, version } => {
                let mut commands = vec![JoinCommand::Setting {
                    key: "server-disclaimer".into(),
                    value: true,
                }];
                commands.extend(self.connect(address, Some(version), bundle));
                return commands;
            }
            Popup::Info(_) => return Vec::new(),
        }
        self.save_remote(false)
    }
    fn activate(&mut self, id: usize, bundle: &Bundle) -> Vec<JoinCommand> {
        match id {
            0 => self.shown = false,
            1 | 15 => {}
            2 => return vec![JoinCommand::ChooseColor],
            3 => {
                self.popup = Some(Popup::Address {
                    index: None,
                    value: self.address_draft.clone(),
                })
            }
            4 => return self.refresh_local(),
            5 => {
                self.cancel_reconnect_timer();
                return vec![JoinCommand::CancelConnect];
            }
            6 => self.popup = Some(Popup::Info("@join.info".into())),
            10..=12 => {
                let section = id - 10;
                self.collapsed[section] = !self.collapsed[section];
                return vec![JoinCommand::Setting {
                    key: format!("collapsed-{}", self.section_key(section)),
                    value: self.collapsed[section],
                }];
            }
            13 => {
                self.sort_ping = !self.sort_ping;
                return vec![
                    JoinCommand::Setting {
                        key: "sort-servers-ping".into(),
                        value: self.sort_ping,
                    },
                    self.refresh_community(),
                ];
            }
            14 => {
                self.show_hidden = !self.show_hidden;
                return vec![self.refresh_community()];
            }
            16 => return vec![self.refresh_community()],
            20 => {
                if matches!(self.popup.take(), Some(Popup::Disclaimer { .. })) {
                    return vec![JoinCommand::Setting {
                        key: "server-disclaimer".into(),
                        value: false,
                    }];
                }
            }
            21 => return self.accept_popup(bundle),
            22 => {}
            1000..=99_999 => {
                let index = (id - 1000) / 8;
                match (id - 1000) % 8 {
                    0 => {
                        let server = &self.remote[index];
                        if let Some(host) = &server.host {
                            return vec![JoinCommand::PreConnect {
                                source: JoinHost::Saved(index),
                                host: host.clone(),
                            }];
                        }
                        return self.connect(server.address.clone(), None, bundle);
                    }
                    1 | 2 => {
                        let other = if (id - 1000) % 8 == 1 {
                            index - 1
                        } else {
                            index + 1
                        };
                        self.remote.swap(index, other);
                        return self.save_remote(true);
                    }
                    3 => return vec![self.remote[index].ping(self.remote_generation, index)],
                    4 => {
                        self.popup = Some(Popup::Address {
                            index: Some(index),
                            value: self.remote[index].address.display_ip(),
                        })
                    }
                    5 => self.popup = Some(Popup::Delete(index)),
                    _ => unreachable!(),
                }
            }
            100_000..=199_999 => {
                let index = id - 100_000;
                return vec![JoinCommand::PreConnect {
                    source: JoinHost::Local(index),
                    host: self.local[index].clone(),
                }];
            }
            200_000..=999_999 => {
                let group = &mut self.groups[(id - 200_000) / 2];
                let favorite = (id - 200_000) % 2 == 0;
                let value = if favorite {
                    &mut group.favorite
                } else {
                    &mut group.hidden
                };
                *value = !*value;
                return vec![JoinCommand::Setting {
                    key: format!(
                        "{}-{}",
                        group.group.key(),
                        if favorite { "favorite" } else { "hidden" }
                    ),
                    value: *value,
                }];
            }
            1_000_000.. => {
                let card = (id - 1_000_000) / 2;
                let host = &self.groups[card / 10_000].hosts[card % 10_000];
                if id % 2 == 1 {
                    self.remote.push(RemoteServer::new(SavedServer {
                        ip: host.address.clone(),
                        port: host.port,
                    }));
                    return self.save_remote(false);
                }
                return vec![JoinCommand::PreConnect {
                    source: JoinHost::Community(card / 10_000, card % 10_000),
                    host: host.clone(),
                }];
            }
            _ => unreachable!(),
        }
        Vec::new()
    }
    fn active_fields(&self) -> &'static [usize] {
        if !self.shown || self.connecting {
            return &[];
        }
        match self.popup {
            Some(Popup::Address { .. }) => &[2],
            Some(_) => &[],
            None if self.community_enabled => &[0, 1],
            None => &[0],
        }
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.fields.focus_id(self.active_fields())
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.fields.cancel_native_repeat(field_id);
    }
    pub fn tooltip_targets(&mut self, bundle: &Bundle) -> Vec<TooltipTarget> {
        if !self.community_enabled || self.popup.is_some() || self.connecting {
            return Vec::new();
        }
        let mut targets = Vec::new();
        for (id, bounds, _) in self.buttons() {
            let key = match id {
                13 if self.sort_ping => "@servers.sortping",
                13 => "@servers.sortplayers",
                14 => "@servers.showhidden",
                200_000..=999_999 if id % 2 == 1 => {
                    if self.groups[(id - 200_000) / 2].hidden {
                        "@server.hidden"
                    } else {
                        "@server.shown"
                    }
                }
                _ => continue,
            };
            targets.push(self.tooltips.target(id, bounds, bundle.resolve(key)));
        }
        targets
    }
    fn prepare_fields(&mut self, metrics: &impl TextMetrics) {
        let s = self.frame.scale;
        if let Some(Popup::Address { value, .. }) = &self.popup {
            let bounds = self.address_field();
            self.fields.prepare(2, value, bounds, s, self.mobile, metrics);
        } else if self.popup.is_none() && !self.connecting {
            let name = self.name_field();
            self.fields.prepare(0, &self.name, name, s, self.mobile, metrics);
            if self.community_enabled {
                let search = self.rows().0.into_iter()
                    .find(|row| matches!(row.kind, RowKind::Search)).unwrap();
                let bounds = self.search_controls(search.bounds).0;
                self.fields.prepare(1, &self.search, bounds, s, self.mobile, metrics);
            }
        }
    }
    pub fn input_with_metrics(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        self.prepare_fields(metrics);
        let target = if matches!(event, UiInput::PointerDown | UiInput::PointerUp) {
            match self.frame.hits(self.buttons()) {
                Some(1) => Some(0),
                Some(15) => Some(1),
                Some(22) => Some(2),
                _ => None,
            }
        } else {
            None
        };
        let active = self.active_fields();
        let response = self.fields.input(active, target, self.frame.pointer, &event, metrics)?;
        let mut actions = response.actions;
        if let Some((index, text)) = response.changed {
            match index {
                0 => {
                    self.name = text;
                    actions.push(UiAction::JoinCommand(JoinCommand::Name(self.name.clone())));
                }
                1 => {
                    self.search = text;
                    self.update_search();
                }
                2 => {
                    let Some(Popup::Address { value, .. }) = &mut self.popup else {
                        unreachable!();
                    };
                    *value = text;
                    self.address_draft.clone_from(value);
                    actions.push(UiAction::JoinCommand(JoinCommand::AddressDraft(value.clone())));
                }
                _ => unreachable!(),
            }
        }
        if response.enter == Some(1) {
            actions.push(UiAction::JoinCommand(self.refresh_community()));
        }
        actions.extend(self.input(event, bundle).into_iter().map(UiAction::JoinCommand));
        Ok(actions)
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle) -> Vec<JoinCommand> {
        let active = self.popup.is_none() && !self.connecting;
        match event {
            UiInput::PointerMoved { x, y } => {
                let previous = self.frame.pointer;
                self.frame.pointer = [x, y];
                if active {
                    let pane = self.scroll_pane();
                    let height = self.rows().1;
                    if self.scroll.drag(previous, [x, y], pane, height, self.frame.scale) {
                        self.frame.pressed = None;
                    }
                }
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits(self.buttons());
                if active && self.frame.pressed != Some(15) {
                    let pane = self.scroll_pane();
                    let height = self.rows().1;
                    if self.scroll.press(self.frame.pointer, pane, height, self.frame.scale) {
                        self.frame.pressed = None;
                    }
                }
            }
            UiInput::PointerUp => {
                self.scroll.release();
                let pressed = self.frame.pressed.take();
                if let Some(id) = self
                    .frame
                    .hits(self.buttons())
                    .filter(|id| Some(*id) == pressed)
                {
                    return self.activate(id, bundle);
                }
            }
            UiInput::KeyEscape => {
                if self.connecting {
                    self.cancel_reconnect_timer();
                    return vec![JoinCommand::CancelConnect];
                }
                if self.popup.take().is_none() {
                    self.shown = false;
                }
            }
            UiInput::KeyF5 if self.popup.is_none() && !self.connecting => return self.refresh(),
            UiInput::KeyEnter if !self.connecting => {
                if matches!(&self.popup, Some(Popup::Address { value, .. }) if !value.is_empty() && !self.network_active)
                    || matches!(self.popup, Some(Popup::Delete(_) | Popup::Info(_)))
                {
                    return self.accept_popup(bundle);
                }
            }
            UiInput::Scroll { amount } if active => {
                let pane = self.scroll_pane();
                let height = self.rows().1;
                self.scroll.wheel(amount, pane, height);
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn version_string(&self, host: &Host, bundle: &Bundle) -> String {
        if host.version == -1 {
            bundle.format(
                "server.version",
                &[bundle.resolve("@server.custombuild"), ""],
            )
        } else if host.version == 0 {
            bundle.resolve("@server.outdated").into()
        } else if host.version != self.version.build && self.version.build != -1 {
            format!(
                "\n{} {}",
                bundle.format(
                    "server.version",
                    &[&host.version.to_string(), &host.version_type]
                ),
                bundle.resolve(if host.version < self.version.build {
                    "@server.outdated"
                } else {
                    "@server.outdated.client"
                })
            )
        } else if host.version == self.version.build && host.version_type == self.version.kind {
            String::new()
        } else {
            bundle.format(
                "server.version",
                &[
                    &host.version.to_string(),
                    if host.version_type == "official" {
                        ""
                    } else {
                        &host.version_type
                    },
                ],
            )
        }
    }
    fn draw_host(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        host: &Host,
        b: Bounds,
        local: bool,
        community: bool,
    ) {
        let s = self.frame.scale;
        let banned = local && self.steam && host.description == "[banned]";
        let mut title = format!("{}   {}", host.name, self.version_string(host, bundle));
        if banned {
            title.push_str("[red]\u{e817} [banned]");
        }
        let header_height = if community { 45.0 } else { 36.0 } * s;
        let body = Bounds::new(b.x, b.y, b.width, b.height - header_height);
        let header_y = b.y + body.height;
        list.color = Pal::GRAY;
        list.rect(b.x, header_y, b.width, header_height);
        list.nine_patch("white-pane", body.rect(), s);
        let left = b.x + 10.0 * s;
        let title_width = b.width - if community { 55.0 } else { 20.0 } * s;
        list.push_clip([left, header_y, title_width, header_height]);
        list.color = WHITE;
        if community {
            list.text_wrapped(
                title,
                [left, header_y + header_height / 2.0],
                title_width,
                s,
                align::LEFT,
                FontKind::Outline,
            );
        } else {
            list.text(
                title.replace('\n', " "),
                [left, header_y + header_height / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
        }
        list.pop_clip();

        let mut count = format!(
            "{}{}",
            if host.players == 0 {
                "[lightgray]"
            } else {
                "[accent]"
            },
            host.players,
        );
        if host.player_limit > 0 {
            count.push_str(&format!("[lightgray]/[accent]{}", host.player_limit));
        }
        count.push_str("[lightgray]");
        let players = bundle.format(
            if host.players == 1 && host.player_limit <= 0 {
                "players.single"
            } else {
                "players"
            },
            &[&count],
        );
        let mode = host.mode_name.clone().unwrap_or_else(|| {
            bundle
                .resolve(&format!("@{}", host.mode.name_key()))
                .to_owned()
        });
        let map = format!(
            "[lightgray]{}[lightgray] / {mode}",
            bundle.format("save.map", &[&host.map_name]),
        )
        .replace('\n', " ");

        let line = 25.0 * s;
        let top = header_y - 6.0 * s;
        let width = body.width - 20.0 * s;
        let mut y = top;
        if !banned && !host.description.is_empty() {
            let mut newlines = 0;
            let description: String = host
                .description
                .chars()
                .filter(|ch| {
                    if *ch == '\n' {
                        newlines += 1;
                        newlines < 3
                    } else {
                        true
                    }
                })
                .collect();
            // Keep the player count, map and latency visible below a wrapped description.
            y = b.y + 6.0 * s + if host.ping > 0 { 3.0 } else { 2.0 } * line;
            list.push_clip([left, y, width, top - y]);
            list.text_wrapped(
                format!("[gray]{description}"),
                [left, top],
                width,
                s,
                align::TOP | align::LEFT,
                FontKind::Default,
            );
            list.pop_clip();
        }
        list.push_clip([left, b.y, width, body.height]);
        list.text(
            format!("[lightgray]{players}"),
            [left, y - line / 2.0],
            s,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        list.text(
            map,
            [left, y - line * 1.5],
            s,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        if host.ping > 0 {
            list.color = Pal::GRAY;
            list.text(
                format!("{} {}ms", icon_code("chartBar").unwrap(), host.ping),
                [left, y - line * 2.5],
                s,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
        }
        list.pop_clip();
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        self.prepare_fields(metrics);
        let title = match &self.popup {
            Some(Popup::Address { index: Some(_), .. }) => "@server.edit",
            Some(Popup::Address { index: None, .. }) => "@server.add",
            Some(Popup::Disclaimer { .. }) => "@warning",
            Some(Popup::Delete(_)) => "@confirm",
            _ => "@joingame",
        };
        self.frame.background(list, bundle, styles, title);
        let s = self.frame.scale;
        if let Some(popup) = &self.popup {
            match popup {
                Popup::Address { value, .. } => {
                    let field = self.address_field();
                    list.color = WHITE;
                    list.text(
                        bundle.resolve("@joingame.ip"),
                        [field.x - 5.0 * s, field.y + field.height / 2.0],
                        s,
                        0.0,
                        align::RIGHT,
                        FontKind::Default,
                    );
                    self.fields.draw(2, list, styles, metrics, assets);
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
                        !value.is_empty() && !self.network_active,
                    );
                }
                Popup::Delete(_) | Popup::Disclaimer { .. } => {
                    let disclaimer = matches!(popup, Popup::Disclaimer { .. });
                    self.frame.message(
                        list,
                        bundle.resolve(if disclaimer {
                            "@servers.disclaimer"
                        } else {
                            "@server.delete"
                        }),
                        self.frame
                            .center(if self.mobile { 400.0 } else { 500.0 }, 180.0),
                    );
                    self.frame.button(
                        list,
                        bundle,
                        styles,
                        20,
                        self.frame.footer(0, 2),
                        if disclaimer { "@back" } else { "@cancel" },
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
                Popup::Info(text) => {
                    self.frame
                        .message(list, bundle.resolve(text), self.frame.center(400.0, 180.0));
                    self.frame.button(
                        list,
                        bundle,
                        styles,
                        20,
                        self.frame.footer(0, 1),
                        "@ok",
                        true,
                    );
                }
            }
            list.reset();
            return;
        }
        if self.connecting {
            self.frame.label(
                list,
                bundle,
                if self.reconnecting() {
                    "@reconnecting"
                } else {
                    "@connecting"
                },
                self.frame.center(400.0, 100.0),
            );
            self.frame.button(
                list,
                bundle,
                styles,
                5,
                self.frame.footer(0, 1),
                "@cancel",
                true,
            );
            list.reset();
            return;
        }
        let name = self.name_field();
        list.color = WHITE;
        list.text(
            bundle.resolve("@name"),
            [name.x - 10.0 * s, name.y + name.height / 2.0],
            s,
            0.0,
            align::RIGHT,
            FontKind::Default,
        );
        self.fields.draw(0, list, styles, metrics, assets);
        self.frame
            .player_color(list, styles, 2, self.color_button(), self.color);
        let p = self.pane();
        let (rows, content_height) = self.rows();
        let mut clip = self.scroll_pane();
        clip.width = SettingsScroll::content_width(clip, content_height, s);
        list.push_clip(clip.rect());
        for row in rows {
            let b = row.bounds;
            if b.y + b.height <= p.y || b.y >= p.y + p.height {
                continue;
            }
            match row.kind {
                RowKind::Section(section) => {
                    list.color = Pal::ACCENT;
                    list.rect(b.x, b.y, b.width, 3.0 * s);
                    list.text(
                        bundle.resolve(self.section_key(section)),
                        [b.x + 10.0 * s, b.y + b.height / 2.0],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    self.frame.icon_button(
                        list,
                        styles,
                        10 + section,
                        Bounds::new(b.x + b.width - 40.0 * s, b.y, 40.0 * s, b.height),
                        if self.collapsed[section] {
                            "downOpen"
                        } else {
                            "upOpen"
                        },
                        "emptyi",
                        true,
                        false,
                    );
                    if section == 2 {
                        self.frame.icon_button(
                            list,
                            styles,
                            13,
                            Bounds::new(b.x + b.width - 130.0 * s, b.y, 40.0 * s, b.height),
                            if self.sort_ping {
                                "chartBar"
                            } else {
                                "players"
                            },
                            "emptyi",
                            true,
                            false,
                        );
                        self.frame.icon_button(
                            list,
                            styles,
                            14,
                            Bounds::new(b.x + b.width - 85.0 * s, b.y, 40.0 * s, b.height),
                            if self.show_hidden {
                                "eyeSmall"
                            } else {
                                "eyeOffSmall"
                            },
                            "emptyi",
                            true,
                            false,
                        );
                    }
                }
                RowKind::Message(message) => {
                    let text = if message == "@hosts.discovering.any" {
                        format!(
                            "[accent]{}{}",
                            bundle.resolve(&message),
                            ".".repeat((self.time / 10.0) as usize % 4),
                        )
                    } else if message == "@hosts.none" {
                        bundle.resolve(&message).to_owned()
                    } else {
                        message.clone()
                    };
                    list.color = WHITE;
                    list.nine_patch("button", b.rect(), s);
                    list.text(
                        text,
                        [b.x + 10.0 * s, b.y + b.height / 2.0],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    if message == "@hosts.none" {
                        self.frame.icon_button(
                            list,
                            styles,
                            4,
                            Bounds::new(b.x + b.width - 70.0 * s, b.y, 70.0 * s, b.height),
                            "refresh",
                            "defaulti",
                            true,
                            false,
                        );
                    }
                }
                RowKind::Search => {
                    let (field, button) = self.search_controls(b);
                    list.color = WHITE;
                    list.text(
                        bundle.resolve("@search"),
                        [field.x - 10.0 * s, b.y + b.height / 2.0],
                        s,
                        0.0,
                        align::RIGHT,
                        FontKind::Default,
                    );
                    self.fields.draw(1, list, styles, metrics, assets);
                    self.frame
                        .icon_button(list, styles, 16, button, "zoom", "emptyi", true, false);
                }
                RowKind::Local(index) => {
                    self.draw_host(list, bundle, &self.local[index], b, true, false)
                }
                RowKind::Community(group, host) => {
                    self.draw_host(
                        list,
                        bundle,
                        &self.groups[group].hosts[host],
                        b,
                        false,
                        true,
                    );
                    self.frame.icon_button(
                        list,
                        styles,
                        1_000_001 + 2 * (group * 10_000 + host),
                        self.community_add_button(b),
                        "add",
                        "emptyi",
                        true,
                        false,
                    );
                }
                RowKind::Group(index) => {
                    let group = &self.groups[index];
                    list.color = if group.group.prioritized {
                        Pal::ACCENT
                    } else {
                        Color::LIGHT_GRAY
                    };
                    list.push_clip([b.x, b.y, b.width - 90.0 * s, b.height]);
                    list.text(
                        &group.group.name,
                        [b.x + 6.0 * s, b.y + b.height / 2.0],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.rect(b.x, b.y, b.width - 94.0 * s, 3.0 * s);
                    list.pop_clip();
                    self.frame.icon_button(
                        list,
                        styles,
                        200_000 + index * 2,
                        Bounds::new(b.x + b.width - 90.0 * s, b.y, 40.0 * s, b.height),
                        "star",
                        "emptyi",
                        true,
                        group.favorite,
                    );
                    self.frame.icon_button(
                        list,
                        styles,
                        200_001 + index * 2,
                        Bounds::new(b.x + b.width - 45.0 * s, b.y, 40.0 * s, b.height),
                        if group.hidden {
                            "eyeOffSmall"
                        } else {
                            "eyeSmall"
                        },
                        "grayi",
                        true,
                        false,
                    );
                }
                RowKind::Remote(index) => {
                    let remote = &self.remote[index];
                    let body = Bounds::new(b.x, b.y, b.width, b.height - 36.0 * s);
                    if let Some(host) = remote
                        .host
                        .as_ref()
                        .filter(|_| !remote.refreshing && !remote.failed)
                    {
                        self.draw_host(list, bundle, host, body, false, false);
                    } else {
                        list.color = Pal::GRAY;
                        list.nine_patch("white-pane", body.rect(), s);
                        let text = if remote.refreshing {
                            format!(
                                "{}{}",
                                bundle.resolve("@server.refreshing"),
                                ".".repeat((self.time / 11.0) as usize % 4),
                            )
                        } else {
                            bundle.resolve("@host.invalid").to_owned()
                        };
                        self.frame.message(list, &text, body);
                    }
                    list.color = Pal::GRAY;
                    list.rect(b.x, b.y + b.height - 36.0 * s, b.width, 36.0 * s);
                    list.color = Pal::ACCENT;
                    list.push_clip([
                        b.x,
                        b.y + b.height - 36.0 * s,
                        b.width - 170.0 * s,
                        36.0 * s,
                    ]);
                    list.text(
                        remote.address.display_ip(),
                        [b.x + 8.0 * s, b.y + b.height - 18.0 * s],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Outline,
                    );
                    list.pop_clip();
                    for (op, icon) in ["upOpen", "downOpen", "refresh", "pencil", "trash"]
                        .into_iter()
                        .enumerate()
                    {
                        self.frame.icon_button(
                            list,
                            styles,
                            1001 + index * 8 + op,
                            Bounds::new(
                                b.x + b.width - (5 - op) as f32 * 34.0 * s,
                                b.y + b.height - 36.0 * s,
                                34.0 * s,
                                36.0 * s,
                            ),
                            icon,
                            "emptyi",
                            (op != 0 || index > 0) && (op != 1 || index + 1 < self.remote.len()),
                            false,
                        );
                    }
                }
            }
        }
        list.pop_clip();
        self.scroll.draw(list, styles, self.scroll_pane(), content_height, s);
        for (index, id, text) in [(0, 0, "@back"), (1, 3, "@server.add")] {
            self.frame.button(
                list,
                bundle,
                styles,
                id,
                self.frame.footer(index, 2),
                text,
                id != 3 || !self.network_active,
            );
        }
        if !self.steam && !self.mobile {
            self.frame
                .button(list, bundle, styles, 6, self.help_button(), "?", true);
        }
        if let Some(error) = &self.error {
            self.frame.label(
                list,
                bundle,
                error,
                Bounds::new(p.x, p.y + 8.0 * s, p.width, 54.0 * s),
            );
        }
        list.reset();
    }
}
