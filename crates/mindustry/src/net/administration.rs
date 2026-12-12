// Source: core/src/mindustry/net/Administration.java
use crate::{EntityId, arc::settings::Settings, arc::util::strings::strip_colors};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

#[derive(Clone, Debug)]
pub struct TraceInfo {
    pub ip: String,
    pub uuid: String,
    pub locale: String,
    pub modded: bool,
    pub mobile: bool,
    pub times_joined: i32,
    pub times_kicked: i32,
    pub ips: Vec<String>,
    pub names: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerInfo {
    pub id: String,
    pub last_name: String,
    #[serde(rename = "lastIP")]
    pub last_ip: String,
    pub ips: Vec<String>,
    pub names: Vec<String>,
    pub admin_usid: Option<String>,
    pub times_kicked: i32,
    pub times_joined: i32,
    pub banned: bool,
    pub admin: bool,
    pub last_kicked: i64,
    #[serde(skip)]
    pub last_message_time: i64,
    #[serde(skip)]
    pub last_sync_time: i64,
    #[serde(skip)]
    pub last_sent_message: Option<String>,
    #[serde(skip)]
    pub message_infractions: i32,
    #[serde(skip)]
    pub rate: Ratekeeper,
    #[serde(skip)]
    pub last_interaction_message_tick: f32,
}
impl Default for PlayerInfo {
    fn default() -> Self {
        Self {
            id: String::new(),
            last_name: "<unknown>".into(),
            last_ip: "<unknown>".into(),
            ips: Vec::new(),
            names: Vec::new(),
            admin_usid: None,
            times_kicked: 0,
            times_joined: 0,
            banned: false,
            admin: false,
            last_kicked: 0,
            last_message_time: 0,
            last_sync_time: 0,
            last_sent_message: None,
            message_infractions: 0,
            rate: Ratekeeper::default(),
            last_interaction_message_tick: 0.0,
        }
    }
}
impl PlayerInfo {
    pub fn plain_last_name(&self) -> String {
        strip_colors(&self.last_name)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Ratekeeper {
    pub occurrences: i32,
    pub last_time: i64,
}
impl Ratekeeper {
    pub fn allow(&mut self, now: i64, spacing: i64, cap: i32) -> bool {
        if now - self.last_time > spacing {
            self.occurrences = 0;
            self.last_time = now;
        }
        self.occurrences += 1;
        self.occurrences <= cap
    }
}

#[derive(Clone, Debug)]
pub enum AdministrationEvent {
    PlayerBan(String),
    PlayerUnban(String),
    PlayerIpBan(String),
    PlayerIpUnban(String),
}
#[derive(Default)]
struct IdEncounterInfo {
    initial_time: i64,
    ids: BTreeSet<String>,
}

#[derive(Serialize)]
struct TaggedPlayerInfo<'a> {
    #[serde(rename = "class")]
    class: &'static str,
    #[serde(flatten)]
    info: &'a PlayerInfo,
}
#[derive(Serialize, Deserialize)]
struct TaggedLong {
    #[serde(rename = "class")]
    class: String,
    value: i64,
}

pub struct Administration {
    pub player_info: BTreeMap<String, PlayerInfo>,
    pub banned_ips: Vec<String>,
    pub whitelist_ids: Vec<String>,
    pub subnet_bans: Vec<String>,
    pub kicked_ips: BTreeMap<String, i64>,
    pub dos_blacklist: BTreeSet<String>,
    pub banned_names: Vec<String>,
    pub events: Vec<AdministrationEvent>,
    modified: bool,
    encountered_ids_for_ip: BTreeMap<String, IdEncounterInfo>,
    chat_filters: Vec<Box<dyn FnMut(EntityId, &str) -> Option<String>>>,
    action_filters: Vec<Box<dyn for<'a> FnMut(&PlayerAction<'a>) -> bool>>,
}
impl Administration {
    pub fn load(settings: &Settings) -> io::Result<Self> {
        let mut result = Self {
            player_info: settings.get_json("player-data", BTreeMap::new),
            banned_ips: settings.get_json("ip-bans", Vec::new),
            whitelist_ids: settings.get_json("whitelist-ids", Vec::new),
            subnet_bans: settings.get_json("banned-subnets", Vec::new),
            kicked_ips: settings
                .get_json::<BTreeMap<String, TaggedLong>>("ip-kicks", BTreeMap::new)
                .into_iter()
                .map(|(key, tagged)| (key, tagged.value))
                .collect(),
            dos_blacklist: BTreeSet::new(),
            banned_names: Vec::new(),
            events: Vec::new(),
            modified: false,
            encountered_ids_for_ip: BTreeMap::new(),
            chat_filters: Vec::new(),
            action_filters: Vec::new(),
        };
        for pattern in settings.get_json::<Vec<String>>("banned-names", Vec::new) {
            match name_ban::compile(&pattern) {
                Ok(_) => result.banned_names.push(pattern),
                // Administration.load skips malformed entries individually. An
                // unsupported Java feature is not evidence of a bad saved rule.
                Err(error) if error.kind() == io::ErrorKind::InvalidInput => continue,
                Err(error) => {
                    return Err(io::Error::new(error.kind(), format!("banned-names {pattern:?}: {error}")));
                }
            }
        }
        Ok(result)
    }
    pub fn save(&mut self) {
        self.modified = true;
    }
    pub fn get_player_limit(settings: &Settings, headless: bool) -> i32 {
        settings.get_int_or("playerlimit", if headless { 30 } else { 0 })
    }
    pub fn set_player_limit(settings: &mut Settings, limit: i32) {
        settings.put(
            "playerlimit",
            crate::arc::settings::SettingValue::Int(limit),
        );
    }
    pub fn is_strict(settings: &Settings) -> bool {
        settings.get_bool("strict")
    }
    pub fn allows_custom_clients(settings: &Settings) -> bool {
        settings.get_bool("allow-custom")
    }
    pub fn is_whitelist_enabled(settings: &Settings) -> bool {
        settings.get_bool("whitelist")
    }
    pub fn get_subnet_bans(&self) -> &[String] {
        &self.subnet_bans
    }
    pub fn get_banned_ips(&self) -> &[String] {
        &self.banned_ips
    }
    pub fn add_chat_filter(
        &mut self,
        filter: impl FnMut(EntityId, &str) -> Option<String> + 'static,
    ) {
        self.chat_filters.push(Box::new(filter));
    }
    pub fn add_action_filter(
        &mut self,
        filter: impl for<'a> FnMut(&PlayerAction<'a>) -> bool + 'static,
    ) {
        self.action_filters.push(Box::new(filter));
    }
    /// Additional plugin filters run after the built-in spam filter, in registration order.
    pub fn filter_message_for_player(
        &mut self,
        player: EntityId,
        id: &str,
        message: &str,
        local: bool,
        admin: bool,
        now: i64,
        settings: &Settings,
    ) -> ChatDecision {
        let mut current = match self.filter_message(id, message, local, admin, now, settings) {
            ChatDecision::Allowed(current) => current,
            suppressed => return suppressed,
        };
        for filter in &mut self.chat_filters {
            match filter(player, &current) {
                Some(value) => current = value,
                None => return ChatDecision::Filtered,
            }
        }
        ChatDecision::Allowed(current)
    }
    pub fn allow_action(
        &mut self,
        id: &str,
        local: bool,
        action: &PlayerAction<'_>,
        now_ms: i64,
        tick: f32,
        settings: &Settings,
    ) -> ActionDecision {
        if action.player.is_none() {
            return ActionDecision::Allowed;
        }
        if !matches!(
            action.action_type,
            ActionType::BreakBlock | ActionType::PlaceBlock | ActionType::CommandUnits
        ) && settings.get_bool("antiSpam")
            && !local
        {
            let info = self.get_info(id);
            if !info.rate.allow(
                now_ms,
                i64::from(settings.get_int("interactRateWindow")) * 1000,
                settings.get_int("interactRateLimit"),
            ) {
                if info.rate.occurrences > settings.get_int("interactRateKick") {
                    return ActionDecision::Denied {
                        message: None,
                        kick: Some(("You are interacting with too many blocks.".into(), 30_000)),
                    };
                }
                let show = tick - info.last_interaction_message_tick >= 120.0;
                if show {
                    info.last_interaction_message_tick = tick;
                }
                return ActionDecision::Denied {
                    message: show
                        .then(|| "[scarlet]You are interacting with blocks too quickly.".into()),
                    kick: None,
                };
            }
        }
        for filter in &mut self.action_filters {
            if !filter(action) {
                return ActionDecision::Denied {
                    message: None,
                    kick: None,
                };
            }
        }
        ActionDecision::Allowed
    }
    pub fn force_save(&mut self, settings: &mut Settings) -> io::Result<()> {
        if self.modified {
            // Arc Json ObjectMap values have unknown declared types. Preserve
            // its runtime class tags; without them Java would read JsonValue,
            // not PlayerInfo/Long, when reopening the dedicated-server settings.
            let players: BTreeMap<_, _> = self
                .player_info
                .iter()
                .map(|(key, info)| {
                    (
                        key,
                        TaggedPlayerInfo {
                            class: "mindustry.net.Administration$PlayerInfo",
                            info,
                        },
                    )
                })
                .collect();
            let kicks: BTreeMap<_, _> = self
                .kicked_ips
                .iter()
                .map(|(key, value)| {
                    (
                        key,
                        TaggedLong {
                            class: "java.lang.Long".into(),
                            value: *value,
                        },
                    )
                })
                .collect();
            settings.put_json("player-data", &players)?;
            settings.put_json("ip-kicks", &kicks)?;
            settings.put_json("ip-bans", &self.banned_ips)?;
            settings.put_json("whitelist-ids", &self.whitelist_ids)?;
            settings.put_json("banned-subnets", &self.subnet_bans)?;
            settings.put_json("banned-names", &self.banned_names)?;
            self.modified = false;
        }
        Ok(())
    }
    pub fn get_info(&mut self, id: &str) -> &mut PlayerInfo {
        if !self.player_info.contains_key(id) {
            self.save();
        }
        self.player_info
            .entry(id.to_owned())
            .or_insert_with(|| PlayerInfo {
                id: id.into(),
                ..PlayerInfo::default()
            })
    }
    pub fn get_info_optional(&self, id: &str) -> Option<&PlayerInfo> {
        self.player_info.get(id)
    }
    pub fn update_player_joined(&mut self, id: &str, ip: &str, name: &str) {
        let info = self.get_info(id);
        info.last_name = name.into();
        info.last_ip = ip.into();
        info.times_joined += 1;
        if !info.names.iter().any(|value| value == name) {
            info.names.push(name.into());
        }
        if !info.ips.iter().any(|value| value == ip) {
            info.ips.push(ip.into());
        }
    }
    pub fn get_kick_time(&mut self, id: &str, ip: &str) -> i64 {
        self.get_info(id)
            .last_kicked
            .max(self.kicked_ips.get(ip).copied().unwrap_or(0))
    }
    pub fn handle_kicked(&mut self, id: &str, ip: &str, duration: i64, now: i64) {
        let expires = self
            .kicked_ips
            .get(ip)
            .copied()
            .unwrap_or(0)
            .max(now + duration);
        self.kicked_ips.insert(ip.into(), expires);
        let info = self.get_info(id);
        info.times_kicked += 1;
        info.last_kicked = info.last_kicked.max(now + duration);
    }
    pub fn pardon(&mut self, id: &str) -> bool {
        let Some(info) = self.player_info.get_mut(id) else {
            return false;
        };
        info.last_kicked = 0;
        self.kicked_ips.remove(&info.last_ip);
        true
    }
    pub fn blacklist_dos(&mut self, address: &str) {
        self.dos_blacklist.insert(address.into());
    }
    pub fn unblacklist_dos(&mut self, address: &str) {
        self.dos_blacklist.remove(address);
    }
    pub fn is_dos_blacklisted(&self, address: &str) -> bool {
        self.dos_blacklist.contains(address)
    }
    pub fn add_subnet_ban(&mut self, address: &str) {
        self.subnet_bans.push(address.into());
        self.save();
    }
    pub fn remove_subnet_ban(&mut self, address: &str) {
        self.subnet_bans.retain(|value| value != address);
        self.save();
    }
    pub fn is_subnet_banned(&self, address: &str) -> bool {
        self.subnet_bans
            .iter()
            .any(|prefix| address.starts_with(prefix))
    }
    pub fn add_name_ban(&mut self, pattern: &str) -> io::Result<()> {
        name_ban::compile(pattern)?;
        self.banned_names.push(pattern.into());
        self.save();
        Ok(())
    }
    pub fn is_name_banned(&self, name: &str) -> io::Result<bool> {
        for pattern in &self.banned_names {
            if name_ban::compile(pattern)?.is_match(name) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub fn ban_player(&mut self, id: &str) -> bool {
        self.ban_player_id(id) || {
            let ip = self.get_info(id).last_ip.clone();
            self.ban_player_ip(&ip)
        }
    }
    pub fn ban_player_id(&mut self, id: &str) -> bool {
        if self.player_info.get(id).is_some_and(|info| info.banned) {
            return false;
        }
        self.get_info(id).banned = true;
        self.save();
        self.events.push(AdministrationEvent::PlayerBan(id.into()));
        true
    }
    pub fn ban_player_ip(&mut self, ip: &str) -> bool {
        if self.banned_ips.iter().any(|value| value == ip) {
            return false;
        }
        for info in self.player_info.values_mut() {
            if info.ips.iter().any(|value| value == ip) {
                info.banned = true;
            }
        }
        self.banned_ips.push(ip.into());
        self.save();
        self.events
            .push(AdministrationEvent::PlayerIpBan(ip.into()));
        true
    }
    pub fn unban_player_ip(&mut self, ip: &str) -> bool {
        let mut found = self.banned_ips.iter().any(|value| value == ip);
        for info in self.player_info.values_mut() {
            if info.ips.iter().any(|value| value == ip) {
                info.banned = false;
                found = true;
            }
        }
        self.banned_ips.retain(|value| value != ip);
        if found {
            self.save();
            self.events
                .push(AdministrationEvent::PlayerIpUnban(ip.into()));
        }
        found
    }
    pub fn unban_player_id(&mut self, id: &str) -> bool {
        let info = self.get_info(id);
        if !info.banned {
            return false;
        }
        info.banned = false;
        let ips = info.ips.clone();
        self.banned_ips.retain(|ip| !ips.contains(ip));
        self.save();
        self.events
            .push(AdministrationEvent::PlayerUnban(id.into()));
        true
    }
    pub fn is_ip_banned(&self, ip: &str) -> bool {
        self.banned_ips.iter().any(|value| value == ip)
            || self.find_by_ip(ip).is_some_and(|info| info.banned)
    }
    pub fn is_id_banned(&mut self, id: &str) -> bool {
        self.get_info(id).banned
    }
    pub fn admin_player(&mut self, id: &str, usid: &str) -> bool {
        let info = self.get_info(id);
        let was = info.admin;
        info.admin = true;
        info.admin_usid = Some(usid.into());
        self.save();
        was
    }
    pub fn unadmin_player(&mut self, id: &str) -> bool {
        let info = self.get_info(id);
        if !info.admin {
            return false;
        }
        info.admin = false;
        self.save();
        true
    }
    pub fn is_admin(&mut self, id: &str, usid: &str) -> bool {
        let info = self.get_info(id);
        info.admin && info.admin_usid.as_deref() == Some(usid)
    }
    pub fn is_whitelisted(&self, id: &str, usid: &str, enabled: bool) -> bool {
        !enabled || self.whitelist_ids.contains(&format!("{usid}{id}"))
    }
    pub fn whitelist(&mut self, id: &str) -> bool {
        let key = format!(
            "{}{id}",
            self.get_info(id).admin_usid.as_deref().unwrap_or("null")
        );
        if self.whitelist_ids.contains(&key) {
            return false;
        }
        self.whitelist_ids.push(key);
        self.save();
        true
    }
    pub fn unwhitelist(&mut self, id: &str) -> bool {
        let key = format!(
            "{}{id}",
            self.get_info(id).admin_usid.as_deref().unwrap_or("null")
        );
        if !self.whitelist_ids.contains(&key) {
            return false;
        }
        self.whitelist_ids.retain(|value| *value != key);
        self.save();
        true
    }
    pub fn get_admins(&self) -> Vec<&PlayerInfo> {
        self.player_info
            .values()
            .filter(|info| info.admin)
            .collect()
    }
    pub fn get_banned(&self) -> Vec<&PlayerInfo> {
        self.player_info
            .values()
            .filter(|info| info.banned)
            .collect()
    }
    pub fn get_whitelisted(&self, enabled: bool) -> Vec<&PlayerInfo> {
        self.player_info
            .values()
            .filter(|info| {
                self.is_whitelisted(
                    &info.id,
                    info.admin_usid.as_deref().unwrap_or("null"),
                    enabled,
                )
            })
            .collect()
    }
    pub fn find_by_ip(&self, ip: &str) -> Option<&PlayerInfo> {
        self.player_info
            .values()
            .find(|info| info.ips.iter().any(|value| value == ip))
    }
    pub fn find_by_ips(&self, ip: &str) -> Vec<&PlayerInfo> {
        self.player_info
            .values()
            .filter(|info| info.ips.iter().any(|value| value == ip))
            .collect()
    }
    pub fn find_by_name(&self, name: &str) -> Vec<&PlayerInfo> {
        self.player_info
            .values()
            .filter(|info| {
                info.last_name.eq_ignore_ascii_case(name)
                    || info.names.iter().any(|value| value == name)
                    || strip_colors(&strip_colors(&info.last_name)) == name
                    || info.ips.iter().any(|value| value == name)
                    || info.id == name
            })
            .collect()
    }
    pub fn search_names(&self, name: &str) -> Vec<&PlayerInfo> {
        self.player_info
            .values()
            .filter(|info| {
                info.names.iter().any(|value| {
                    value.to_lowercase().contains(&name.to_lowercase())
                        || strip_colors(value).trim().to_lowercase().contains(name)
                })
            })
            .collect()
    }
    pub fn check_uuid_changes(
        &mut self,
        address: &str,
        uuid: &str,
        now: i64,
        limit: i32,
        period_hours: i32,
    ) -> bool {
        if limit <= 1 {
            return false;
        }
        let info = self
            .encountered_ids_for_ip
            .entry(address.into())
            .or_default();
        if now - info.initial_time > 1000 * 60 * 60 * i64::from(period_hours) {
            info.ids.clear();
            info.initial_time = now;
        }
        info.ids.insert(uuid.into());
        if info.ids.len() > limit as usize {
            self.ban_player_ip(address);
            return true;
        }
        false
    }
    pub fn filter_message(
        &mut self,
        id: &str,
        message: &str,
        local: bool,
        admin: bool,
        now: i64,
        settings: &Settings,
    ) -> ChatDecision {
        let reset = i64::from(settings.get_int("messageRateLimit")) * 1000;
        if settings.get_bool("antiSpam") && !local && !admin {
            let info = self.get_info(id);
            if reset > 0 && now - info.last_message_time < reset {
                info.message_infractions += 1;
                let kick = settings.get_int("messageSpamKick");
                return ChatDecision::Suppressed {
                    message: format!(
                        "[scarlet]You may only send messages every {} seconds.",
                        reset / 1000
                    ),
                    kick: (kick != 0 && info.message_infractions >= kick)
                        .then(|| ("You have been kicked for spamming.".into(), 120_000)),
                };
            }
            info.message_infractions = 0;
            if info.last_sent_message.as_deref() == Some(message)
                && now - info.last_message_time < 10_000
            {
                return ChatDecision::Suppressed {
                    message: "[scarlet]You may not send the same message twice.".into(),
                    kick: None,
                };
            }
            info.last_sent_message = Some(message.into());
            info.last_message_time = now;
        }
        ChatDecision::Allowed(message.into())
    }
}

// Source: Administration.addNameBan/load/isNameBanned. Java enables only
// CASE_INSENSITIVE: fold ASCII letters, but match complete Unicode characters.
// Never pass the administrator's source through as Rust regex syntax.
mod name_ban {
    use std::{fmt::Write, io, iter::Peekable, str::Chars};

    type Input<'a> = Peekable<Chars<'a>>;

    #[derive(Clone, Copy)]
    struct Flags {
        fold: bool,
        dot_all: bool,
        unix_lines: bool,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum End {
        Strict,
        FinalLine { unix: bool },
    }

    pub(super) struct Pattern {
        regex: regex::Regex,
        end: Option<End>,
    }

    impl Pattern {
        pub(super) fn is_match(&self, name: &str) -> bool {
            if self.regex.is_match(name) {
                return true;
            }
            // A terminal Java $ or \Z may also match immediately before the
            // final line terminator. CRLF is one terminator, never two.
            let prefix = match self.end {
                None | Some(End::Strict) => return false,
                Some(End::FinalLine { unix: true }) => name.strip_suffix('\n'),
                Some(End::FinalLine { unix: false }) => name.strip_suffix("\r\n")
                    .or_else(|| name.strip_suffix('\n'))
                    .or_else(|| name.strip_suffix('\r'))
                    .or_else(|| name.strip_suffix('\u{85}'))
                    .or_else(|| name.strip_suffix('\u{2028}'))
                    .or_else(|| name.strip_suffix('\u{2029}')),
            };
            prefix.is_some_and(|text| self.regex.is_match(text))
        }
    }

    fn invalid(reason: &str) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidInput, format!("Invalid name-ban pattern: {reason}"))
    }

    fn unsupported(feature: &str) -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, format!("Unsupported Java name-ban syntax: {feature}"))
    }

    // Quoting ends at the next \E or at end of input. An escaped backslash
    // outside a quote must not turn a following Q into a quote opener.
    fn expand_quotes(source: &str) -> String {
        let mut input = source.chars().peekable();
        let mut out = String::new();
        let mut quoted = false;
        while let Some(ch) = input.next() {
            if quoted {
                if ch == '\\' && input.next_if_eq(&'E').is_some() {
                    quoted = false;
                } else {
                    write!(out, r"\x{{{:X}}}", ch as u32).unwrap();
                }
            } else if ch == '\\' && input.next_if_eq(&'Q').is_some() {
                quoted = true;
            } else {
                out.push(ch);
                if ch == '\\' {
                    out.extend(input.next());
                }
            }
        }
        out
    }

    enum Atom {
        Literal(char),
        Class(&'static str),
    }

    fn hex(input: &mut Input<'_>, kind: char) -> io::Result<char> {
        let braced = kind == 'x' && input.next_if_eq(&'{').is_some();
        let mut value = 0;
        let mut count = 0;
        let width = if kind == 'x' { 2 } else { 4 };
        while braced || count < width {
            if braced && count != 0 && input.next_if_eq(&'}').is_some() {
                break;
            }
            let digit = input.next().and_then(|ch| ch.to_digit(16))
                .ok_or_else(|| invalid("malformed hexadecimal escape"))?;
            value = value * 16 + digit;
            if value > 0x10ffff {
                return Err(invalid("invalid Unicode code point"));
            }
            count += 1;
        }
        char::from_u32(value).ok_or_else(|| unsupported("UTF-16 surrogate escape"))
    }

    fn escape(input: &mut Input<'_>) -> io::Result<Atom> {
        use Atom::{Class, Literal};
        Ok(match input.next().ok_or_else(|| invalid("trailing backslash"))? {
            'd' => Class("[0-9]"),
            'D' => Class("[^0-9]"),
            'w' => Class("[a-zA-Z0-9_]"),
            'W' => Class("[^a-zA-Z0-9_]"),
            's' => Class(r"[\x09-\x0D ]"),
            'S' => Class(r"[^\x09-\x0D ]"),
            'v' => Class(r"[\x0A-\x0D\x{85}\x{2028}\x{2029}]"),
            'V' => Class(r"[^\x0A-\x0D\x{85}\x{2028}\x{2029}]"),
            'h' => Class(r"[\t \x{A0}\x{1680}\x{180E}\x{2000}-\x{200A}\x{202F}\x{205F}\x{3000}]"),
            'H' => Class(r"[^\t \x{A0}\x{1680}\x{180E}\x{2000}-\x{200A}\x{202F}\x{205F}\x{3000}]"),
            'n' => Literal('\n'),
            'r' => Literal('\r'),
            't' => Literal('\t'),
            'f' => Literal('\x0c'),
            'e' => Literal('\x1b'),
            'a' => Literal('\x07'),
            kind @ ('u' | 'x') => Literal(hex(input, kind)?),
            ch if !ch.is_ascii_alphanumeric() => Literal(ch),
            ch @ ('0'..='9' | 'A' | 'b' | 'B' | 'G' | 'k' | 'N' | 'p' | 'P' | 'R' | 'X' | 'c' | 'Z' | 'z') => {
                return Err(unsupported(&format!(r"\{ch}")));
            }
            _ => return Err(invalid("illegal alphabetic escape")),
        })
    }

    fn literal(out: &mut String, ch: char, fold: bool) {
        if fold && ch.is_ascii_alphabetic() {
            write!(out, "[{}{}]", ch.to_ascii_lowercase(), ch.to_ascii_uppercase()).unwrap();
        } else {
            write!(out, r"\x{{{:X}}}", ch as u32).unwrap();
        }
    }

    fn class_atom(input: &mut Input<'_>) -> io::Result<Atom> {
        match input.next().ok_or_else(|| invalid("unclosed character class"))? {
            '\\' => escape(input),
            '[' => Err(unsupported("nested character class")),
            '&' if input.peek() == Some(&'&') => Err(unsupported("class intersection")),
            ch => Ok(Atom::Literal(ch)),
        }
    }

    fn class(input: &mut Input<'_>, out: &mut String, fold: bool) -> io::Result<()> {
        out.push('[');
        if input.next_if_eq(&'^').is_some() {
            out.push('^');
        }
        // A closing bracket at the start of a Java class is literal.
        loop {
            let start = class_atom(input)?;
            if input.peek() == Some(&'-') && input.clone().nth(1) != Some(']') {
                input.next();
                let (Atom::Literal(first), Atom::Literal(last)) = (start, class_atom(input)?) else {
                    return Err(unsupported("predefined class in a range"));
                };
                if first > last {
                    return Err(invalid("descending character range"));
                }
                write!(out, r"\x{{{:X}}}-\x{{{:X}}}", first as u32, last as u32).unwrap();
                if fold {
                    // Intersect with ASCII before folding. [A-z] also includes punctuation.
                    let (a, b) = (first.max('A'), last.min('Z'));
                    if a <= b {
                        write!(out, "{}-{}", a.to_ascii_lowercase(), b.to_ascii_lowercase()).unwrap();
                    }
                    let (a, b) = (first.max('a'), last.min('z'));
                    if a <= b {
                        write!(out, "{}-{}", a.to_ascii_uppercase(), b.to_ascii_uppercase()).unwrap();
                    }
                }
            } else {
                match start {
                    Atom::Literal(ch) => literal(out, ch, fold),
                    Atom::Class(text) => out.push_str(text),
                }
            }
            if input.next_if_eq(&']').is_some() {
                out.push(']');
                return Ok(());
            }
        }
    }

    fn group(input: &mut Input<'_>, flags: &mut Flags) -> io::Result<bool> {
        if input.next_if_eq(&'?').is_none() || input.next_if_eq(&':').is_some() {
            return Ok(true);
        }
        // A flag-only group changes the rest of the current scope. A colon
        // starts a new scope whose previous flags are restored at its ')'.
        let mut enable = true;
        loop {
            match input.next().ok_or_else(|| invalid("unclosed group"))? {
                'i' => flags.fold = enable,
                's' => flags.dot_all = enable,
                'd' => flags.unix_lines = enable,
                '-' if enable => enable = false,
                ':' => return Ok(true),
                ')' => return Ok(false),
                ch @ ('=' | '!' | '<' | '>' | 'm' | 'u' | 'U' | 'x' | 'c') => {
                    return Err(unsupported(&format!("group or flag '(?{ch}'")));
                }
                _ => return Err(invalid("unknown group or flag")),
            }
        }
    }

    fn count(input: &mut Input<'_>) -> io::Result<i32> {
        let mut digits = String::new();
        while let Some(ch) = input.next_if(char::is_ascii_digit) {
            digits.push(ch);
        }
        digits.parse().map_err(|_| invalid("invalid repetition count"))
    }

    fn repetition(input: &mut Input<'_>, out: &mut String, ch: char) -> io::Result<()> {
        if ch == '{' {
            let min = count(input)?;
            write!(out, "{{{min}").unwrap();
            if input.next_if_eq(&',').is_some() {
                out.push(',');
                if input.peek() != Some(&'}') {
                    let max = count(input)?;
                    if max < min {
                        return Err(invalid("descending repetition range"));
                    }
                    write!(out, "{max}").unwrap();
                }
            }
            if input.next_if_eq(&'}').is_none() {
                return Err(invalid("unclosed repetition"));
            }
            out.push('}');
        } else {
            out.push(ch);
        }
        if input.next_if_eq(&'?').is_some() {
            out.push('?');
        } else if input.peek() == Some(&'+') {
            return Err(unsupported("possessive quantifier"));
        }
        Ok(())
    }

    pub(super) fn compile(source: &str) -> io::Result<Pattern> {
        let source = expand_quotes(source);
        let mut input = source.chars().peekable();
        let mut flags = Flags { fold: true, dot_all: false, unix_lines: false };
        let mut groups = Vec::new();
        let mut out = String::new();
        let mut repeatable = false;
        let mut end = None;

        while let Some(ch) = input.next() {
            match ch {
                '(' => {
                    let saved = flags;
                    if group(&mut input, &mut flags)? {
                        groups.push(saved);
                        out.push_str("(?:");
                    }
                    repeatable = false;
                    continue;
                }
                ')' => {
                    flags = groups.pop().ok_or_else(|| invalid("unmatched closing parenthesis"))?;
                    out.push(')');
                }
                '|' => {
                    out.push('|');
                    repeatable = false;
                    continue;
                }
                '*' | '+' | '?' | '{' => {
                    if !repeatable {
                        if ch == '{' && input.peek().is_some_and(char::is_ascii_digit) {
                            return Err(unsupported("standalone counted repetition"));
                        }
                        return Err(invalid("quantifier without a preceding atom"));
                    }
                    repetition(&mut input, &mut out, ch)?;
                    repeatable = false;
                    continue;
                }
                '[' => class(&mut input, &mut out, flags.fold)?,
                '.' => out.push_str(if flags.dot_all {
                    "(?s:.)"
                } else if flags.unix_lines {
                    "."
                } else {
                    r"[^\r\n\x{85}\x{2028}\x{2029}]"
                }),
                '^' => out.push_str(r"\A"),
                // Each name starts a fresh Matcher and calls find() once, so
                // the previous-match position for \G is the start of input.
                '\\' if input.next_if(|&ch| matches!(ch, 'A' | 'G')).is_some() => out.push_str(r"\A"),
                '\\' if input.next_if_eq(&'z').is_some() => {
                    if matches!(end, Some(End::FinalLine { .. })) {
                        return Err(unsupported("mixed strict and final-line anchors"));
                    }
                    end = Some(End::Strict);
                    out.push_str(r"\z");
                }
                '$' | '\\' if ch == '$' || input.next_if_eq(&'Z').is_some() => {
                    // The prefix check is exact only at the end of a branch,
                    // with no subsequent consuming group or strict end test.
                    let mut tail = input.clone();
                    for _ in 0..groups.len() {
                        if tail.next() != Some(')') {
                            return Err(unsupported("nonterminal end anchor"));
                        }
                    }
                    let anchor = End::FinalLine { unix: flags.unix_lines };
                    if !matches!(tail.next(), None | Some('|')) || end.is_some_and(|old| old != anchor) {
                        return Err(unsupported("nonterminal or mixed end anchors"));
                    }
                    end = Some(anchor);
                    out.push_str(r"\z");
                }
                '\\' => match escape(&mut input)? {
                    Atom::Literal(ch) => literal(&mut out, ch, flags.fold),
                    Atom::Class(text) => out.push_str(text),
                },
                ch => literal(&mut out, ch, flags.fold),
            }
            repeatable = true;
        }
        if !groups.is_empty() {
            return Err(invalid("unclosed group"));
        }
        let regex = regex::Regex::new(&out).map_err(|error| unsupported(&error.to_string()))?;
        Ok(Pattern { regex, end })
    }
}

#[derive(Clone, Debug)]
pub enum ChatDecision {
    Allowed(String),
    Suppressed {
        message: String,
        kick: Option<(String, i64)>,
    },
    Filtered,
}
#[derive(Clone, Debug)]
pub enum ActionDecision {
    Allowed,
    Denied {
        message: Option<String>,
        kick: Option<(String, i64)>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionType {
    BreakBlock,
    PlaceBlock,
    Rotate,
    Configure,
    WithdrawItem,
    DepositItem,
    Control,
    BuildSelect,
    Command,
    RemovePlanned,
    CommandUnits,
    CommandBuilding,
    Respawn,
    PickupBlock,
    DropPayload,
    PingLocation,
}
pub struct PlayerAction<'a> {
    pub player: Option<EntityId>,
    pub action_type: ActionType,
    pub tile: Option<crate::TilePosition>,
    pub block: Option<crate::ctype::ContentRef>,
    pub rotation: i32,
    pub config: Option<&'a crate::io::type_io::Object>,
    pub item: Option<crate::ContentId>,
    pub item_amount: i32,
    pub unit: Option<EntityId>,
    pub payload: Option<crate::world::blocks::payloads::PayloadRef>,
    pub plans: Option<&'a [i32]>,
    pub unit_ids: Option<&'a [i32]>,
    pub unit_command: Option<crate::ContentId>,
    pub building_positions: Option<&'a [i32]>,
    pub ping_text: Option<&'a str>,
    pub ping_x: f32,
    pub ping_y: f32,
}

// Source: core/src/mindustry/net/Administration.java (Config)
use crate::arc::settings::SettingValue;

pub struct ConfigDefinition {
    pub name: &'static str,
    pub key: &'static str,
    pub description: &'static str,
    pub default: SettingValue,
}

pub fn config_definitions(headless: bool) -> Vec<ConfigDefinition> {
    vec![
        ConfigDefinition {
            name: "name",
            key: "servername",
            description: "The server name as displayed on clients.",
            default: SettingValue::String("Server".into()),
        },
        ConfigDefinition {
            name: "desc",
            key: "desc",
            description: "The server description, displayed under the name. Max 100 characters.",
            default: SettingValue::String("off".into()),
        },
        ConfigDefinition {
            name: "port",
            key: "port",
            description: "The port to host on.",
            default: SettingValue::Int(6567),
        },
        ConfigDefinition {
            name: "autoUpdate",
            key: "autoUpdate",
            description: "Whether to auto-update and exit when a new bleeding-edge update arrives.",
            default: SettingValue::Bool(false),
        },
        ConfigDefinition {
            name: "showConnectMessages",
            key: "showConnectMessages",
            description: "Whether to display connect/disconnect messages.",
            default: SettingValue::Bool(true),
        },
        ConfigDefinition {
            name: "enableVotekick",
            key: "enableVotekick",
            description: "Whether votekick is enabled.",
            default: SettingValue::Bool(true),
        },
        ConfigDefinition {
            name: "startCommands",
            key: "startCommands",
            description: "Commands run at startup. This should be a comma-separated list.",
            default: SettingValue::String("".into()),
        },
        ConfigDefinition {
            name: "logging",
            key: "logging",
            description: "Whether to log everything to files.",
            default: SettingValue::Bool(true),
        },
        ConfigDefinition {
            name: "strict",
            key: "strict",
            description: "Whether strict mode is on - corrects positions and prevents duplicate UUIDs.",
            default: SettingValue::Bool(true),
        },
        ConfigDefinition {
            name: "antiSpam",
            key: "antiSpam",
            description: "Whether spammers are automatically kicked and rate-limited.",
            default: SettingValue::Bool(headless),
        },
        ConfigDefinition {
            name: "interactRateWindow",
            key: "interactRateWindow",
            description: "Block interaction rate limit window, in seconds.",
            default: SettingValue::Int(6),
        },
        ConfigDefinition {
            name: "interactRateLimit",
            key: "interactRateLimit",
            description: "Block interaction rate limit.",
            default: SettingValue::Int(25),
        },
        ConfigDefinition {
            name: "interactRateKick",
            key: "interactRateKick",
            description: "How many times a player must interact inside the window to get kicked.",
            default: SettingValue::Int(60),
        },
        ConfigDefinition {
            name: "messageRateLimit",
            key: "messageRateLimit",
            description: "Message rate limit in seconds. 0 to disable.",
            default: SettingValue::Int(0),
        },
        ConfigDefinition {
            name: "messageSpamKick",
            key: "messageSpamKick",
            description: "How many times a player must send a message before the cooldown to get kicked. 0 to disable.",
            default: SettingValue::Int(3),
        },
        ConfigDefinition {
            name: "packetSpamLimit",
            key: "packetSpamLimit",
            description: "Limit for packet count sent within 3sec that will lead to a blacklist + kick.",
            default: SettingValue::Int(300),
        },
        ConfigDefinition {
            name: "uuidChangeLimit",
            key: "uuidChangeLimit",
            description: "Limit for how many UUID changes an IP can send in the time frame specified by uuidChangeTimePeriod before it gets banned.",
            default: SettingValue::Int(10),
        },
        ConfigDefinition {
            name: "uuidChangeTimePeriod",
            key: "uuidChangeTimePeriod",
            description: "Time window for the uuidChangeLimit config, in hours.",
            default: SettingValue::Int(3),
        },
        ConfigDefinition {
            name: "chatSpamLimit",
            key: "chatSpamLimit",
            description: "Limit for chat packet count sent within 2sec that will lead to a blacklist + kick. Not the same as a rate limit.",
            default: SettingValue::Int(20),
        },
        ConfigDefinition {
            name: "socketInput",
            key: "socket",
            description: "Allows a local application to control this server through a local TCP socket.",
            default: SettingValue::Bool(false),
        },
        ConfigDefinition {
            name: "socketInputPort",
            key: "socketInputPort",
            description: "The port for socket input.",
            default: SettingValue::Int(6859),
        },
        ConfigDefinition {
            name: "socketInputAddress",
            key: "socketInputAddress",
            description: "The bind address for socket input.",
            default: SettingValue::String("localhost".into()),
        },
        ConfigDefinition {
            name: "allowCustomClients",
            key: "allow-custom",
            description: "Whether custom clients are allowed to connect.",
            default: SettingValue::Bool(!headless),
        },
        ConfigDefinition {
            name: "whitelist",
            key: "whitelist",
            description: "Whether the whitelist is used.",
            default: SettingValue::Bool(false),
        },
        ConfigDefinition {
            name: "motd",
            key: "motd",
            description: "The message displayed to people on connection.",
            default: SettingValue::String("off".into()),
        },
        ConfigDefinition {
            name: "autosave",
            key: "autosave",
            description: "Whether the periodically save the map when playing.",
            default: SettingValue::Bool(false),
        },
        ConfigDefinition {
            name: "autosaveAmount",
            key: "autosaveAmount",
            description: "The maximum amount of autosaves. Older ones get replaced.",
            default: SettingValue::Int(10),
        },
        ConfigDefinition {
            name: "autosaveSpacing",
            key: "autosaveSpacing",
            description: "Spacing between autosaves in seconds.",
            default: SettingValue::Int(60 * 5),
        },
        ConfigDefinition {
            name: "debug",
            key: "debug",
            description: "Enable debug logging.",
            default: SettingValue::Bool(false),
        },
        ConfigDefinition {
            name: "snapshotInterval",
            key: "snapshotInterval",
            description: "Client entity snapshot interval in ms.",
            default: SettingValue::Int(200),
        },
        ConfigDefinition {
            name: "autoPause",
            key: "autoPause",
            description: "Whether the game should pause when nobody is online.",
            default: SettingValue::Bool(false),
        },
        ConfigDefinition {
            name: "roundExtraTime",
            key: "roundExtraTime",
            description: "Time before loading a new map after the gameover, in seconds.",
            default: SettingValue::Int(12),
        },
        ConfigDefinition {
            name: "maxLogLength",
            key: "maxLogLength",
            description: "The Maximum log file size, in bytes.",
            default: SettingValue::Int(1024 * 1024 * 5),
        },
        ConfigDefinition {
            name: "logCommands",
            key: "logCommands",
            description: "Whether player commands should be logged.",
            default: SettingValue::Bool(true),
        },
    ]
}

pub fn install_config_defaults(settings: &mut Settings, headless: bool) {
    for config in config_definitions(headless) {
        settings.defaults(config.key, config.default);
    }
}
