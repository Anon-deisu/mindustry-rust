// Source: core/src/mindustry/ui/dialogs/JoinDialog.java
use super::network_widgets::DialogFrame;
use crate::{
    arc::{
        graphics::Color,
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
        settings::{SettingValue, Settings},
        util::strings::{parse_long, strip_colors},
    },
    core::Version,
    graphics::draw::{DrawList, FontKind, align},
    io::data::Reads,
    net::{Host, host::HostRef, server_group::ServerGroup},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        menu_builder::MenuAssetSource,
    },
};
use serde::{Deserialize, Serialize};

/// JoinDialog.Server: only the persisted address, not a second network Host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedServer {
    pub ip: String,
    // Arc Json omits fields equal to the Server() prototype, including port 0.
    #[serde(default, skip_serializing_if = "SavedServer::zero_port")]
    pub port: i32,
}
impl SavedServer {
    fn zero_port(port: &i32) -> bool {
        *port == 0
    }

    // LegacyIO.readServers uses DataInputStream's modified UTF and signed ints.
    // Desktop reloads "servers" on each show, so persist before retiring the old key.
    pub fn import_legacy(settings: &mut Settings) -> std::io::Result<()> {
        let Some(bytes) = settings.get_bytes("server-list") else {
            return Ok(());
        };
        let mut input = Reads::new(bytes);
        let count = input.read_i32()?;
        let mut servers = Vec::new();
        if count > 0 {
            input.read_utf()?; // Serialized type name.
            for _ in 0..count {
                servers.push(Self { ip: input.read_utf()?, port: input.read_i32()? });
            }
        }
        settings.put_json("servers", &servers)?;
        settings.remove("server-list");
        Ok(())
    }

    pub fn parse(text: &str) -> Self {
        let parts = if text.matches(':').count() > 1 {
            // Server.setIP takes substring(1, indexOf("]:")) for an IPv6 endpoint.
            text.split_once("]:").and_then(|(prefix, port)| {
                let mut host = prefix.chars();
                host.next()?;
                Some((host.as_str(), port))
            })
        } else {
            text.rsplit_once(':')
        };
        // Java Integer.parseInt accepts Character.digit and signed decimal ints.
        // The wider parser keeps every i32, including MIN, distinct from bad input.
        if let Some((ip, suffix)) = parts
            && let Ok(port) = i32::try_from(parse_long(suffix, i64::MIN))
        {
            return Self { ip: ip.into(), port };
        }
        // Missing or malformed ports keep the complete text, including a trailing colon.
        Self { ip: text.into(), port: 6567 }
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
    PingReconnect {
        generation: u64,
        ip: String,
        port: i32,
    },
    PreConnect {
        host: HostRef,
    },
    Connect {
        ip: String,
        port: i32,
    },
    CancelConnect,
}

struct RemoteServer {
    address: SavedServer,
    host: Option<HostRef>,
    pending_ping: Option<u64>,
    error: Option<String>,
}
impl RemoteServer {
    fn new(address: SavedServer) -> Self {
        Self { address, host: None, pending_ping: None, error: None }
    }
}

const FAVORITE_COUNT_OFFSET: i32 = 9_999_999;

struct CommunityGroup {
    group: ServerGroup,
    hidden: bool,
    favorite: bool,
    player_count: i32,
    hosts: Vec<HostRef>,
}
enum Popup {
    Address { index: Option<usize> },
    Delete(usize),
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
    pub reconnecting: bool,
    pub discovery_running: bool,
    pub community_enabled: bool,
    pub community_status: String,
    pub last_address: Option<SavedServer>,
    pub error: Option<String>,
    pub generation: u64,
    frame: DialogFrame,
    version: Version,
    remote: Vec<RemoteServer>,
    remote_generation: u64,
    local: Vec<HostRef>,
    groups: Vec<CommunityGroup>,
    // Header order is separate from the catalog indices used by ping replies.
    community_order: Vec<usize>,
    collapsed: [bool; 3],
    sort_ping: bool,
    show_hidden: bool,
    search: String,
    scroll: f32,
    focused: usize,
    popup: Option<Popup>,
    address_draft: String,
    reconnect_generation: u64,
    reconnect_elapsed: f32,
    name_editor: Option<TextField>,
    search_editor: Option<TextField>,
    address_editor: Option<TextField>,
    field_style: TextFieldStyle,
    text_commands: Vec<TextFieldCommand>,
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
            reconnecting: false,
            discovery_running: false,
            community_enabled: true,
            community_status: "Community server catalog: awaiting backend connection".into(),
            last_address: None,
            error: None,
            generation: 0,
            frame: DialogFrame::default(),
            version: Version::current(),
            remote: Vec::new(),
            remote_generation: 0,
            local: Vec::new(),
            groups: Vec::new(),
            community_order: Vec::new(),
            collapsed: [false; 3],
            sort_ping: true,
            show_hidden: false,
            search: String::new(),
            scroll: 0.0,
            focused: 0,
            popup: None,
            address_draft: String::new(),
            reconnect_generation: 0,
            reconnect_elapsed: 0.0,
            name_editor: None,
            search_editor: None,
            address_editor: None,
            field_style: TextFieldStyle::default(),
            text_commands: Vec::new(),
        }
    }
}
impl JoinDialog {
    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.field_style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.frame.scale);
    }
    pub fn take_text_commands(&mut self) -> Vec<TextFieldCommand> {
        std::mem::take(&mut self.text_commands)
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for editor in [&mut self.name_editor, &mut self.search_editor, &mut self.address_editor].into_iter().flatten() {
            editor.cancel_native_repeat(field_id);
        }
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.connecting { return None; }
        let editor = match &self.popup {
            Some(Popup::Address { .. }) => self.address_editor.as_ref(),
            Some(_) => None,
            None if self.focused == 1 => self.name_editor.as_ref(),
            None if self.focused == 15 && self.community_enabled => self.search_editor.as_ref(),
            None => None,
        };
        editor.filter(|editor| editor.focused()).map(TextField::instance_id)
    }
    fn prepare_text(&mut self, bundle: &Bundle, metrics: &impl TextMetrics) {
        let name_bounds = self.name_field();
        let search_bounds = self.rows(metrics).0.into_iter()
            .find(|row| matches!(row.kind, RowKind::Search)).map(|row| row.bounds);
        if matches!(self.popup, None | Some(Popup::Delete(_))) {
            let name = self.name_editor.get_or_insert_with(|| {
                let mut editor = TextField::new(&self.name, metrics);
                editor.max_length = 40; // Vars.maxNameLength
                editor.set_cursor_position(self.name.encode_utf16().count());
                editor
            });
            name.set_bounds(name_bounds, metrics);
            if let Some(bounds) = search_bounds {
                let search = self.search_editor.get_or_insert_with(|| TextField::new(&self.search, metrics));
                search.set_bounds(bounds, metrics);
                search.message_text = Some(bundle.resolve("@search").to_owned());
            }
        }
        if matches!(self.popup, Some(Popup::Address { .. })) {
            let s = self.frame.scale;
            let label = metrics.width(bundle.resolve("@joingame.ip"), FontKind::Default, s) + 5.0 * s;
            let mut bounds = self.frame.center(320.0 + label / s, 54.0);
            bounds.x += label;
            bounds.width -= label;
            self.address_editor.as_mut().unwrap().set_bounds(bounds, metrics);
        }
        let active = self.shown && !self.connecting;
        for (id, editor) in [(1, &mut self.name_editor), (15, &mut self.search_editor), (22, &mut self.address_editor)] {
            if let Some(editor) = editor {
                editor.style = self.field_style.clone();
                editor.scale = self.frame.scale;
                editor.mobile = self.mobile;
                let focused = active && id == self.focused && match &self.popup {
                    Some(Popup::Address { .. }) => id == 22,
                    Some(_) => false,
                    None => id == 1 || (id == 15 && search_bounds.is_some()),
                };
                if editor.focused() && !focused && editor.composition.is_some() {
                    editor.text_input(&TextFieldInput::ImeCancel, metrics);
                }
                editor.set_focused(focused);
                editor.prepare(metrics);
                editor.input(&UiInput::PointerMoved { x: self.frame.pointer[0], y: self.frame.pointer[1] }, metrics);
            }
        }
    }
    fn input_text(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> (bool, Vec<JoinCommand>) {
        if !self.shown || self.connecting { return (false, Vec::new()); }
        let (id, editor) = match &self.popup {
            Some(Popup::Address { .. }) if self.focused == 22 => (22, self.address_editor.as_mut()),
            Some(_) => return (false, Vec::new()),
            None if self.focused == 1 => (1, self.name_editor.as_mut()),
            None if self.focused == 15 && self.community_enabled => (15, self.search_editor.as_mut()),
            None => return (false, Vec::new()),
        };
        let editor = editor.unwrap();
        // A commit may arrive without an empty preedit first. Compare it
        // against the real IP even if it matches the selected candidate.
        if id == 22 && editor.composition.is_some() && matches!(event, UiInput::TextField(TextFieldInput::ImeCommit(_))) {
            editor.text_input(&TextFieldInput::ImeCancel, metrics);
        }
        // Arc paste fires changes for deleting the selection and inserting its
        // replacement, even when the final IP equals the edit prefill.
        let replaced_address = id == 22
            && matches!(event, UiInput::TextField(
                TextFieldInput::ClipboardPaste(_) | TextFieldInput::ClipboardPasteUtf16 { .. }
            ))
            && !editor.selection_utf16().is_empty();
        let response = editor.input(event, metrics);
        let text = (response.changed || (response.handled && replaced_address)).then(|| editor.text().unwrap());
        let mut commands = Vec::new();
        if let Some(text) = text {
            match id {
                1 => {
                    self.name = text;
                    commands.push(JoinCommand::Name(self.name.clone()));
                }
                15 => {
                    // The TextField retains typed case and spacing; only the
                    // serverSearch query receives Java's changed callback.
                    self.search = text.trim_matches(|ch| ch <= '\u{20}')
                        .split(' ').filter(|part| !part.is_empty()).collect::<Vec<_>>()
                        .join(" ").to_lowercase();
                }
                22 => {
                    self.address_draft = text.clone();
                    commands.push(JoinCommand::AddressDraft(text));
                }
                _ => unreachable!(),
            }
        }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {},
                TextFieldCommand::TraverseFocus { .. } => {
                    // Only these TextFields participate in this dialog's
                    // traversal; address is the only field in its popup.
                    if self.popup.is_none() && self.community_enabled {
                        self.focused = if id == 1 { 15 } else { 1 };
                    }
                }
                command => self.text_commands.push(command),
            }
        }
        (response.handled, commands)
    }
    pub fn load(&mut self, settings: &Settings, version: &Version) {
        self.name = settings.get_string_or("name", "").into();
        self.name_editor = None;
        self.color = Color::rgba8888(settings.get_int_or("color-0", -1) as u32);
        self.version = version.clone();
        self.steam = version.is_steam;
        self.address_draft = settings.get_string_or("ip", "").into();
        self.sort_ping = settings.get_bool_or("sort-servers-ping", true);
        self.community_enabled = settings.get_bool_or("communityservers", true);
        for (index, key) in ["@servers.local", "@servers.remote", "@servers.global"]
            .into_iter()
            .enumerate()
        {
            self.collapsed[index] = settings.get_bool_or(&format!("collapsed-{key}"), false);
        }
        let saved: Vec<SavedServer> = settings.get_json("servers", Vec::new);
        // Desktop re-enters load on every show. Keep the existing lastHost
        // handles when the persisted records are still the same ordered list.
        if !self.remote.iter().map(|server| &server.address).eq(saved.iter()) {
            self.remote = saved.into_iter().map(RemoteServer::new).collect();
        }
    }
    pub fn show(&mut self) {
        self.name_editor = None;
        self.search_editor = None;
        self.popup = None;
        self.focused = 0;
        self.frame.pressed = None;
        self.shown = true;
        self.scroll = 0.0;
        self.error = None;
    }
    pub fn show_info_once(&mut self, settings: &mut Settings) {
        if !self.steam && !settings.get_bool_or("joininfo", false) {
            settings.put("joininfo", SettingValue::Bool(true));
            self.popup = Some(Popup::Info("@join.info".into()));
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    pub fn refresh(&mut self) -> Vec<JoinCommand> {
        self.generation += 1;
        self.error = None;
        self.discovery_running = true;
        self.local.clear();
        let mut commands = vec![JoinCommand::Discover {
            generation: self.generation,
        }];
        for index in 0..self.remote.len() {
            commands.push(self.refresh_server(index));
        }
        if self.community_enabled {
            commands.push(self.refresh_community());
        }
        commands
    }
    fn refresh_server(&mut self, index: usize) -> JoinCommand {
        self.remote_generation += 1;
        let server = &mut self.remote[index];
        server.pending_ping = Some(self.remote_generation);
        server.error = None;
        JoinCommand::Ping {
            generation: self.remote_generation,
            index,
            ip: server.address.ip.clone(),
            port: server.address.port,
        }
    }
    fn save_remote(&mut self, reuse_hosts: bool) -> Vec<JoinCommand> {
        let mut commands = vec![JoinCommand::SaveServers(self.saved_servers())];
        for index in 0..self.remote.len() {
            if reuse_hosts && self.remote[index].host.is_some() {
                // moveRemote rebuilds a known card from its original lastHost.
                self.remote[index].pending_ping = None;
                self.remote[index].error = None;
            } else {
                commands.push(self.refresh_server(index));
            }
        }
        commands
    }
    fn refresh_community(&mut self) -> JoinCommand {
        self.groups.clear();
        self.community_order.clear();
        JoinCommand::RefreshCommunity { generation: self.generation }
    }
    pub fn add_local_host(&mut self, generation: u64, host: Host) {
        if generation != self.generation {
            return;
        }
        self.local.push(HostRef::new(host));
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
        // An edit, deletion, move, or newer ping can retire this exact request.
        let Some(server) = self.remote.get_mut(index)
            .filter(|server| server.pending_ping == Some(generation)) else { return; };
        server.pending_ping = None;
        match result {
            Ok(host) => {
                server.host = Some(HostRef::new(host));
                server.error = None;
            }
            Err(message) => {
                server.error = Some(message);
            }
        }
    }
    pub fn set_community_groups(&mut self, groups: Vec<ServerGroup>, settings: &Settings) {
        self.groups = groups
            .into_iter()
            .map(|group| {
                let favorite = settings.get_bool_or(&format!("{}-favorite", group.key()), false);
                CommunityGroup {
                    hidden: settings.get_bool_or(&format!("{}-hidden", group.key()), false),
                    favorite,
                    player_count: if favorite { FAVORITE_COUNT_OFFSET } else { 0 },
                    group,
                    hosts: Vec::new(),
                }
            })
            .collect();
        // JoinDialog.refreshCommunity starts halfway through the shuffled list.
        // Prioritized headers reserve their place but stay invisible until a reply.
        let middle = self.groups.len() / 2;
        self.community_order = (middle..self.groups.len()).chain(0..middle)
            .filter(|&index| {
                let group = &self.groups[index];
                (!group.hidden || self.show_hidden) && (group.group.prioritized || group.favorite)
            })
            .collect();
    }
    pub fn add_community_host(&mut self, generation: u64, group: usize, host: Host) {
        if generation != self.generation {
            return;
        }
        let entry = &self.groups[group];
        if (entry.hidden && !self.show_hidden) || !self.matches(entry, &host) {
            return;
        }
        // In ping mode ordinary groups are inserted on their first matching
        // reply, not reordered later by the minimum ping of any one host.
        if entry.hosts.is_empty() && !self.community_order.contains(&group) {
            self.community_order.push(group);
        }
        let entry = &mut self.groups[group];
        let mut needs_sort = false;
        if !self.sort_ping && !strip_colors(&host.name).to_lowercase().contains("hub") {
            let count = if entry.player_count >= FAVORITE_COUNT_OFFSET {
                host.players.wrapping_add(FAVORITE_COUNT_OFFSET)
            } else {
                host.players
            };
            needs_sort = count > entry.player_count;
            entry.player_count = entry.player_count.max(count);
        }
        entry.hosts.push(HostRef::new(host));
        if needs_sort {
            let groups = &self.groups;
            self.community_order.sort_by_key(|&index| std::cmp::Reverse(groups[index].player_count));
        }
    }
    /// Source Timer.schedule(1, 1): probe once per second until a real reply.
    pub fn reconnect(&mut self) -> bool {
        if self.last_address.as_ref().is_none_or(|address| address.ip.is_empty()) {
            return false;
        }
        self.reconnect_generation += 1;
        self.reconnect_elapsed = 0.0;
        self.reconnecting = true;
        self.connecting = true;
        self.error = None;
        true
    }
    pub fn update(&mut self, delta_ticks: f32) -> Vec<JoinCommand> {
        if !self.reconnecting {
            return Vec::new();
        }
        self.reconnect_elapsed += delta_ticks;
        if self.reconnect_elapsed < 60.0 {
            return Vec::new();
        }
        self.reconnect_elapsed -= 60.0;
        let address = self.last_address.as_ref().unwrap();
        vec![JoinCommand::PingReconnect {
            generation: self.reconnect_generation,
            ip: address.ip.clone(),
            port: address.port,
        }]
    }
    pub fn reconnect_ping_result(
        &mut self,
        generation: u64,
        result: Result<Host, String>,
        bundle: &Bundle,
    ) -> Vec<JoinCommand> {
        if !self.reconnecting || generation != self.reconnect_generation {
            return Vec::new();
        }
        // The original error callback keeps polling; it does not report a connection.
        if result.is_err() {
            return Vec::new();
        }
        self.reconnecting = false;
        self.connecting = false;
        self.connect(self.last_address.clone().unwrap(), None, bundle)
    }
    fn cancel_reconnect_timer(&mut self) {
        self.reconnecting = false;
        self.reconnect_generation += 1;
        self.reconnect_elapsed = 0.0;
    }
    pub fn begin_connecting(&mut self) {
        self.cancel_reconnect_timer();
        self.connecting = true;
        self.error = None;
    }
    /// Hide Join/add on the successful client socket callback and again on
    /// world-load completion, as JoinDialog.connect/NetClient.finishConnecting do.
    /// The separate loading fragment retains its progress and cancel callback.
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
        let width = self.target_width() * self.columns() as f32;
        Bounds::new(
            (self.frame.width - width) / 2.0,
            84.0 * self.frame.scale,
            width,
            self.frame.height - 230.0 * self.frame.scale,
        )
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
    fn matches(&self, group: &CommunityGroup, host: &Host) -> bool {
        self.search.is_empty()
            || group.group.name.to_lowercase().contains(&self.search)
            || [
                host.name.as_str(),
                host.description.as_str(),
                host.map_name.as_str(),
                host.mode_name.as_deref().unwrap_or(""),
            ]
            .into_iter()
            .any(|text| strip_colors(&text.to_lowercase()).contains(&self.search))
    }
    // The address wraps in the space left by the five controls. Keep the
    // remote row's content height below the tallest header in each column group.
    fn address_width(&self) -> f32 {
        self.target_width() - (6.0 + 10.0 + 5.0 * 34.0) * self.frame.scale
    }
    fn rows(&self, metrics: &impl TextMetrics) -> (Vec<Row>, f32) {
        let p = self.pane();
        let s = self.frame.scale;
        let mut y = p.y + p.height + self.scroll;
        let mut rows = Vec::new();
        let columns = self.columns();
        let width = self.target_width();
        for section in 0..if self.community_enabled { 3 } else { 2 } {
            y -= 56.0 * s;
            rows.push(Row {
                bounds: Bounds::new(p.x, y, p.width, 52.0 * s),
                kind: RowKind::Section(section),
            });
            // The search row belongs to the section, outside the Collapser.
            if section == 2 {
                y -= 64.0 * s;
                rows.push(Row {
                    bounds: Bounds::new(p.x, y, p.width - 54.0 * s, 54.0 * s),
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
                let mut height = 206.0 * s;
                for index in 0..count {
                    if index % columns == 0 {
                        if section == 1 {
                            let header = self.remote[index..(index + columns).min(count)]
                                .iter()
                                .map(|server| metrics.wrapped_height(
                                    &server.address.display_ip(), FontKind::Outline, s, self.address_width(),
                                ))
                                .fold(36.0 * s, f32::max);
                            height = 170.0 * s + header;
                        }
                        y -= height + 6.0 * s;
                    }
                    rows.push(Row {
                        bounds: Bounds::new(
                            p.x + (index % columns) as f32 * width,
                            y,
                            width - 6.0 * s,
                            height,
                        ),
                        kind: if section == 0 {
                            RowKind::Local(index)
                        } else {
                            RowKind::Remote(index)
                        },
                    });
                }
            } else {
                if self.groups.is_empty() && !self.community_status.is_empty() {
                    y -= 70.0 * s;
                    rows.push(Row {
                        bounds: Bounds::new(p.x, y, p.width, 64.0 * s),
                        kind: RowKind::Message(self.community_status.clone()),
                    });
                }
                for &group_index in &self.community_order {
                    let group = &self.groups[group_index];
                    if group.group.prioritized && group.hosts.is_empty() {
                        continue;
                    }
                    y -= 46.0 * s;
                    rows.push(Row {
                        bounds: Bounds::new(p.x, y, p.width, 42.0 * s),
                        kind: RowKind::Group(group_index),
                    });
                    for host_index in 0..group.hosts.len() {
                        if host_index % columns == 0 {
                            y -= 180.0 * s;
                        }
                        rows.push(Row {
                            bounds: Bounds::new(
                                p.x + (host_index % columns) as f32 * width,
                                y,
                                width - 6.0 * s,
                                174.0 * s,
                            ),
                            kind: RowKind::Community(group_index, host_index),
                        });
                    }
                }
            }
        }
        (rows, p.y + p.height + self.scroll - y)
    }
    fn community_card_id(group: usize, host: usize) -> usize {
        1_000_000 + 2 * (group * 10_000 + host)
    }
    fn community_add_bounds(&self, card: Bounds) -> Bounds {
        let size = 45.0 * self.frame.scale;
        Bounds::new(card.x + card.width - size, card.y + card.height - size, size, size)
    }
    fn search_button(field: Bounds) -> Bounds {
        Bounds::new(field.x + field.width, field.y, field.height, field.height)
    }
    // The add dialog owns one TextField. Editing sets its display text, while
    // Add reuses the live draft, selection and caret left by the last close.
    fn open_address(&mut self, index: Option<usize>, metrics: &impl TextMetrics) {
        let editor = self.address_editor.get_or_insert_with(|| {
            let mut field = TextField::new(&self.address_draft, metrics);
            field.max_length = 100;
            field
        });
        if let Some(index) = index {
            editor.set_text(&self.remote[index].address.display_ip(), metrics);
        }
        self.popup = Some(Popup::Address { index });
    }
    fn can_save_address(&self) -> bool {
        !self.address_draft.is_empty() && !self.network_active
    }
    fn address_button(&self, ok: bool) -> Bounds {
        let s = self.frame.scale;
        let offset = if ok { 4.0 } else { -144.0 };
        Bounds::new(self.frame.width / 2.0 + offset * s, 8.0 * s, 140.0 * s, 60.0 * s)
    }
    // UI.showConfirm uses a packed dialog, with the buttons directly below
    // its wrapped message. Drawing and hit testing use the same layout.
    fn delete_layout(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> (Bounds, Bounds, [Bounds; 2]) {
        let s = self.frame.scale;
        let width = (500.0 * s).min(self.frame.width - 64.0 * s);
        let height = metrics.wrapped_height(bundle.resolve("@server.delete"), FontKind::Default, s, width);
        let title = metrics.line_height(FontKind::Default, s);
        let panel = self.frame.center(width / s + 40.0, (title + height) / s + 126.0);
        let message = Bounds::new(panel.x + 20.0 * s, panel.y + 84.0 * s, width, height);
        let w = (200.0 * s).min((width - 4.0 * s) / 2.0);
        let buttons = [-w - 2.0 * s, 2.0 * s].map(|offset| {
            Bounds::new(self.frame.width / 2.0 + offset, panel.y + 16.0 * s, w, 54.0 * s)
        });
        (panel, message, buttons)
    }
    fn buttons(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> Vec<(usize, Bounds, bool)> {
        if let Some(popup) = &self.popup {
            return match popup {
                Popup::Info(_) => vec![(20, self.frame.footer(0, 1), true)],
                Popup::Address { .. } => vec![
                    (20, self.address_button(false), true),
                    (21, self.address_button(true), self.can_save_address()),
                    (22, self.address_editor.as_ref().unwrap().bounds, true),
                ],
                Popup::Delete(_) => {
                    let (_, _, [cancel, ok]) = self.delete_layout(bundle, metrics);
                    vec![(20, cancel, true), (21, ok, true)]
                }
            };
        }
        if self.connecting {
            return Vec::new();
        }
        let mut buttons = vec![
            (0, self.frame.footer(0, 2), true),
            (3, self.frame.footer(1, 2), true),
            (1, self.name_field(), true),
            (2, self.color_button(), true),
        ];
        if !self.steam && !self.mobile {
            buttons.push((6, self.help_button(), true));
        }
        let p = self.pane();
        let s = self.frame.scale;
        for row in self.rows(metrics).0 {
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
                    buttons.push((10 + section, clip(b), true));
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
                    buttons.push((1000 + index * 8, clip(b), !self.network_active));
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
                    buttons.push((15, clip(b), true));
                    buttons.push((16, clip(Self::search_button(b)), true));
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
                    let id = Self::community_card_id(group, host);
                    buttons.push((id, clip(b), !self.network_active));
                    buttons.push((id + 1, clip(self.community_add_bounds(b)), true));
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
                "{}\n{}",
                bundle.resolve(reason),
                bundle.format(
                    "server.versions",
                    &[&self.version.build.to_string(), &version.to_string()]
                )
            )));
            return Vec::new();
        }
        vec![JoinCommand::Connect {
            ip: address.ip,
            port: address.port,
        }]
    }
    /// Called after ClientPreConnectEvent has returned; listener edits to the
    /// actual card's Host determine both the version check and connection target.
    pub fn connect_host(&mut self, host: &HostRef, bundle: &Bundle) -> Vec<JoinCommand> {
        let host = host.borrow();
        self.connect(
            SavedServer { ip: host.address.clone(), port: host.port },
            Some(host.version),
            bundle,
        )
    }
    pub fn connect_to(&mut self, ip: String, port: i32, bundle: &Bundle) -> Vec<JoinCommand> {
        self.connect(SavedServer { ip, port }, None, bundle)
    }
    fn accept_popup(&mut self, metrics: &impl TextMetrics) -> Vec<JoinCommand> {
        let popup = self.popup.take().unwrap();
        match popup {
            Popup::Address { index } => {
                // JoinDialog reads settings.ip. setText and IME preedit only
                // change the visible field until the changed listener runs.
                let address = SavedServer::parse(&self.address_draft);
                match index {
                    Some(index) => {
                        let server = &mut self.remote[index];
                        if server.address != address {
                            server.address = address;
                            server.host = None;
                        }
                    }
                    None => self.remote.push(RemoteServer::new(address)),
                }
            }
            Popup::Delete(index) => {
                self.remote.remove(index);
            }
            Popup::Info(_) => return Vec::new(),
        }
        // Editing a wrapped address or removing a row can shorten the scroll pane.
        self.scroll = self.scroll.min((self.rows(metrics).1 - self.pane().height).max(0.0));
        self.save_remote(false)
    }
    fn activate(&mut self, id: usize, bundle: &Bundle, metrics: &impl TextMetrics) -> Vec<JoinCommand> {
        match id {
            0 => self.shown = false,
            1 | 15 => self.focused = id,
            2 => return vec![JoinCommand::ChooseColor],
            3 => self.open_address(None, metrics),
            4 => return self.refresh_local(),
            6 => self.popup = Some(Popup::Info("@join.info".into())),
            10..=12 => {
                let section = id - 10;
                self.collapsed[section] = !self.collapsed[section];
                return vec![JoinCommand::Setting {
                    key: format!(
                        "collapsed-{}",
                        ["@servers.local", "@servers.remote", "@servers.global"][section]
                    ),
                    value: self.collapsed[section],
                }];
            }
            13 => {
                self.sort_ping = !self.sort_ping;
                return vec![
                    JoinCommand::Setting { key: "sort-servers-ping".into(), value: self.sort_ping },
                    self.refresh_community(),
                ];
            }
            14 => {
                self.show_hidden = !self.show_hidden;
                return vec![self.refresh_community()];
            }
            16 => return vec![self.refresh_community()],
            20 => self.popup = None,
            21 => return self.accept_popup(metrics),
            22 => {}
            1000..=99_999 => {
                let index = (id - 1000) / 8;
                match (id - 1000) % 8 {
                    0 => {
                        let server = &self.remote[index];
                        return match &server.host {
                            Some(host) => vec![JoinCommand::PreConnect { host: host.clone() }],
                            None => self.connect(server.address.clone(), None, bundle),
                        };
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
                    3 => return vec![self.refresh_server(index)],
                    4 => self.open_address(Some(index), metrics),
                    5 => self.popup = Some(Popup::Delete(index)),
                    _ => unreachable!(),
                }
            }
            100_000..=199_999 => {
                return vec![JoinCommand::PreConnect {
                    host: self.local[id - 100_000].clone(),
                }];
            }
            200_000..=999_999 => {
                let index = (id - 200_000) / 2;
                let group = &mut self.groups[index];
                let favorite = (id - 200_000) % 2 == 0;
                let value = if favorite {
                    &mut group.favorite
                } else {
                    &mut group.hidden
                };
                *value = !*value;
                if !favorite && *value && !self.show_hidden {
                    self.community_order.retain(|&entry| entry != index);
                }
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
                    let address = {
                        let host = host.borrow();
                        SavedServer { ip: host.address.clone(), port: host.port }
                    };
                    self.remote.push(RemoteServer::new(address));
                    return self.save_remote(false);
                }
                return vec![JoinCommand::PreConnect { host: host.clone() }];
            }
            _ => unreachable!(),
        }
        Vec::new()
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle, metrics: &impl TextMetrics) -> Vec<JoinCommand> {
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
        }
        if matches!(event, UiInput::PointerDown) && !self.connecting {
            // Dialog.show focuses the dialog. UI.update clears field focus
            // when the pointer goes down outside a TextField.
            self.focused = match self.frame.hits(self.buttons(bundle, metrics)) {
                Some(id @ (1 | 15 | 22)) => id,
                _ => 0,
            };
        }
        self.prepare_text(bundle, metrics);
        let enter = matches!(event, UiInput::KeyEnter | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }))
            || (matches!(self.popup, Some(Popup::Delete(_))) && matches!(event, UiInput::KeyShiftEnter));
        if (!enter || self.focused == 22) && !matches!(event, UiInput::KeyEscape) {
            let (handled, commands) = self.input_text(&event, metrics);
            if handled {
                self.prepare_text(bundle, metrics);
                return commands;
            }
        }
        let mut commands = Vec::new();
        match event {
            UiInput::PointerDown => self.frame.pressed = self.frame.hits(self.buttons(bundle, metrics)),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self.frame.hits(self.buttons(bundle, metrics)).filter(|id| Some(*id) == pressed) {
                    commands = self.activate(id, bundle, metrics);
                }
            }
            // The add/edit BaseDialog only binds Cancel and OK. Unlike
            // UI.showConfirm it has no Enter or closeOnBack listener.
            UiInput::KeyEscape if !self.connecting && matches!(self.popup, Some(Popup::Address { .. })) => {
                self.input_text(&UiInput::TextField(TextFieldInput::ImeCancel), metrics);
            }
            UiInput::KeyEscape => {
                if self.connecting {
                    commands.push(JoinCommand::CancelConnect);
                } else if self.popup.take().is_none() {
                    self.shown = false;
                }
            }
            UiInput::KeyF5 if self.popup.is_none() && !self.connecting => commands = self.refresh(),
            _ if enter && !self.connecting => {
                if matches!(self.popup, Some(Popup::Delete(_))) {
                    commands = self.accept_popup(metrics);
                } else if self.focused == 15 && self.community_enabled && self.popup.is_none() {
                    commands.push(self.refresh_community());
                }
            }
            UiInput::Scroll { amount } if self.popup.is_none() => {
                self.scroll = (self.scroll + amount * 48.0 * self.frame.scale)
                    .clamp(0.0, (self.rows(metrics).1 - self.pane().height).max(0.0));
            }
            _ => {}
        }
        self.prepare_text(bundle, metrics);
        commands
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
    fn draw_host(&self, list: &mut DrawList, bundle: &Bundle, host: &Host, bounds: Bounds, right: f32) {
        let s = self.frame.scale;
        list.color = rgba(0x323232dd);
        list.nine_patch("white-pane", bounds.rect(), s);
        let version = self.version_string(host, bundle);
        let limit = if host.player_limit > 0 {
            format!("{}/{}", host.players, host.player_limit)
        } else {
            host.players.to_string()
        };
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
        let mut text = format!("[accent]{}   {}", host.name, version).replace('\n', " ");
        if !description.is_empty() {
            text.push_str(&format!("\n[gray]{description}"));
        }
        text.push_str(&format!(
            "\n[lightgray]{}\n{} / {}",
            bundle.format(
                if host.players == 1 && host.player_limit <= 0 {
                    "players.single"
                } else {
                    "players"
                },
                &[&limit]
            ),
            bundle
                .format("save.map", &[&host.map_name])
                .replace('\n', " "),
            host.mode_name
                .as_deref()
                .map(str::to_owned)
                .unwrap_or_else(|| bundle
                    .resolve(&format!("@{}", host.mode.name_key()))
                    .to_owned()),
        ));
        if host.ping > 0 {
            text.push_str(&format!("\n{}ms", host.ping));
        }
        list.push_clip(bounds.rect());
        self.frame.label(
            list,
            bundle,
            &text,
            Bounds::new(
                bounds.x + 10.0 * s,
                bounds.y + 8.0 * s,
                bounds.width - 20.0 * s - right,
                bounds.height - 16.0 * s,
            ),
        );
        list.pop_clip();
    }
    fn draw_delete(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics) {
        let (panel, message, [cancel, ok]) = self.delete_layout(bundle, metrics);
        let s = self.frame.scale;
        let center = self.frame.width / 2.0;
        let dialog = styles.get("defaultDialog");
        dialog.drawable("stageBackground").unwrap().draw(
            list, Bounds::new(0.0, 0.0, self.frame.width, self.frame.height), s, 1.0,
        );
        dialog.drawable("background").unwrap().draw(list, panel, s, 1.0);
        let line = message.y + message.height + 10.0 * s;
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve("@confirm"), [center, (line + panel.y + panel.height) / 2.0],
            s, 0.0, align::CENTER, FontKind::Default,
        );
        list.rect(message.x, line, message.width, 3.0 * s);
        list.color = WHITE;
        list.text_wrapped(
            bundle.resolve("@server.delete"), [center, message.y + message.height / 2.0],
            message.width, s, align::CENTER, FontKind::Default,
        );
        for (id, bounds, text, icon) in [(20, cancel, "@cancel", "cancel"), (21, ok, "@ok", "ok")] {
            self.frame.button(list, bundle, styles, id, bounds, text, true);
            self.frame.icon_button(
                list, styles, id, Bounds::new(bounds.x, bounds.y, bounds.height, bounds.height),
                icon, "emptyi", true, false,
            );
        }
    }
    pub fn draw(&mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics) {
        self.prepare_text(bundle, metrics);
        let title = match &self.popup {
            Some(Popup::Address { index: Some(_) }) => "@server.edit",
            Some(Popup::Address { index: None }) => "@server.add",
            _ => "@joingame",
        };
        self.frame.background(list, bundle, styles, title);
        if let Some(popup) = &self.popup {
            match popup {
                Popup::Address { .. } => {
                    let s = self.frame.scale;
                    let editor = self.address_editor.as_mut().unwrap();
                    let bounds = editor.bounds;
                    list.color = WHITE;
                    list.text(
                        bundle.resolve("@joingame.ip"),
                        [bounds.x - 5.0 * s, bounds.y + bounds.height / 2.0],
                        s, 0.0, align::RIGHT, FontKind::Default,
                    );
                    editor.draw(list, metrics, 1.0);
                    self.frame.button(
                        list, bundle, styles, 20, self.address_button(false), "@cancel", true,
                    );
                    self.frame.button(
                        list, bundle, styles, 21, self.address_button(true), "@ok", self.can_save_address(),
                    );
                }
                Popup::Delete(_) => {
                    self.draw_servers(list, bundle, styles, metrics);
                    self.draw_delete(list, bundle, styles, metrics);
                }
                Popup::Info(text) => {
                    self.frame
                        .label(list, bundle, text, self.frame.center(500.0, 180.0));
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
        self.draw_servers(list, bundle, styles, metrics);
    }
    fn draw_servers(&mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics) {
        let name = self.name_field();
        let s = self.frame.scale;
        self.frame.label(
            list,
            bundle,
            "@name",
            Bounds::new(name.x - 64.0 * s, name.y, 60.0 * s, name.height),
        );
        self.name_editor.as_mut().unwrap().draw(list, metrics, 1.0);
        let color = self.color_button();
        list.color = self.color;
        list.rect(color.x, color.y, color.width, color.height);
        let p = self.pane();
        list.push_clip(p.rect());
        for row in self.rows(metrics).0 {
            let b = row.bounds;
            match row.kind {
                RowKind::Section(section) => {
                    list.color = rgba(0xffd37fff);
                    list.rect(b.x, b.y, b.width, 3.0 * s);
                    list.text(
                        bundle.resolve(
                            ["@servers.local", "@servers.remote", "@servers.global"][section],
                        ),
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
                            if self.show_hidden { "eye" } else { "eyeOff" },
                            "emptyi",
                            true,
                            false,
                        );
                    }
                }
                RowKind::Message(message) => {
                    self.frame.label(list, bundle, &message, b);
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
                    self.search_editor.as_mut().unwrap().draw(list, metrics, 1.0);
                    self.frame.icon_button(
                        list, styles, 16, Self::search_button(b), "zoom", "emptyi", true, false,
                    );
                }
                RowKind::Local(index) => self.draw_host(list, bundle, &self.local[index].borrow(), b, 0.0),
                RowKind::Community(group, host) => {
                    let add = self.community_add_bounds(b);
                    let card = self.groups[group].hosts[host].borrow();
                    self.draw_host(list, bundle, &card, b, add.width);
                    self.frame.icon_button(
                        list, styles, Self::community_card_id(group, host) + 1,
                        add, "add", "emptyi", true, false,
                    );
                }
                RowKind::Group(index) => {
                    let group = &self.groups[index];
                    self.frame.label(list, bundle, &group.group.name, b);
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
                        if group.hidden { "eyeOff" } else { "eye" },
                        "emptyi",
                        true,
                        false,
                    );
                }
                RowKind::Remote(index) => {
                    let remote = &self.remote[index];
                    let body = Bounds::new(b.x, b.y, b.width, 170.0 * s);
                    if remote.pending_ping.is_some() {
                        self.frame.label(list, bundle, "@server.refreshing", body);
                    } else if let Some(host) = remote.host.as_ref().filter(|_| remote.error.is_none()) {
                        self.draw_host(list, bundle, &host.borrow(), body, 0.0);
                    } else {
                        self.frame.label(list, bundle, "@host.invalid", body);
                    }
                    let header = Bounds::new(b.x, b.y + body.height, b.width, b.height - body.height);
                    list.color = rgba(0x454545ff);
                    list.rect(header.x, header.y, header.width, header.height);
                    list.color = rgba(0xffd37fff);
                    list.text_wrapped(
                        remote.address.display_ip(),
                        [header.x + 10.0 * s, header.y + header.height / 2.0],
                        self.address_width(), s, align::LEFT, FontKind::Outline,
                    );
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
        for (index, id, text) in [(0, 0, "@back"), (1, 3, "@server.add")] {
            self.frame.button(
                list,
                bundle,
                styles,
                id,
                self.frame.footer(index, 2),
                text,
                true,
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
