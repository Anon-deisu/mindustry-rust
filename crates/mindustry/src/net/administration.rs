// Source: core/src/mindustry/net/Administration.java
// Source: core/src/mindustry/entities/comp/PlayerComp.java:uuid,sendMessage
// Source: core/src/mindustry/net/NetConnection.java:kick
use super::{Net, rpc::RpcPacket, rpc_schema::RpcId};
use crate::{
    EntityId,
    arc::{
        settings::Settings,
        util::{Interval, Time, strings::strip_colors},
    },
    io::type_io,
};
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
    pub message_timer: Interval,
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
            message_timer: Interval::default(),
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
            banned_names: settings.get_json("banned-names", Vec::new),
            events: Vec::new(),
            modified: false,
            encountered_ids_for_ip: BTreeMap::new(),
            chat_filters: Vec::new(),
            action_filters: Vec::new(),
        };
        // Administration.load catches malformed persisted Java patterns and
        // keeps loading the remaining bans.
        result
            .banned_names
            .retain(|pattern| compile_pattern(pattern).is_ok());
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
    /// The built-in interaction filter sends its warning or kick synchronously,
    /// before InputHandler rejects the action and decides whether to forward it.
    pub fn allow_player_action(
        &mut self,
        net: &mut Net,
        local: bool,
        action: &PlayerAction<'_>,
        game_time: f32,
        settings: &Settings,
    ) -> io::Result<bool> {
        let Some(player) = action.player else {
            return Ok(true);
        };
        let connection = net
            .connections
            .values()
            .find(|session| session.player == Some(player))
            .map(|session| session.id);
        let uuid = connection.map_or_else(
            || "[LOCAL]".to_owned(),
            |id| net.connections.get(&id).unwrap().uuid.clone(),
        );
        let now = Time::millis();
        match self.allow_action(&uuid, local, action, now, game_time, settings) {
            ActionDecision::Allowed => Ok(true),
            ActionDecision::Denied { message, kick } => {
                if let Some(message) = message {
                    net.send_rpc_to(
                        connection.unwrap(),
                        &RpcPacket::new(RpcId::SendMessage2, |out| {
                            type_io::write_string(out, Some(&message))?;
                            type_io::write_string(out, None)?;
                            out.write_i32(-1)
                        })?,
                    )?;
                }
                if let Some((reason, duration)) = kick {
                    let id = connection.unwrap();
                    let session = net.connections.reference(id);
                    if !session.borrow().kicked {
                        if duration > 0 {
                            self.handle_kicked(&uuid, &session.borrow().address, duration, now);
                        }
                        net.kick_message(id, &reason)?;
                        self.save();
                    }
                }
                Ok(false)
            }
        }
    }
    pub fn allow_action(
        &mut self,
        id: &str,
        local: bool,
        action: &PlayerAction<'_>,
        now_ms: i64,
        game_time: f32,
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
                let show = info.message_timer.get_first(120.0, game_time);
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
        compile_pattern(pattern)?;
        self.banned_names.push(pattern.into());
        self.save();
        Ok(())
    }
    pub fn is_name_banned(&self, name: &str) -> io::Result<bool> {
        for pattern in &self.banned_names {
            if compile_pattern(pattern)?.is_match(name) {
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

enum NamePattern {
    Regular(regex::Regex),
    Extended(regress::Regex),
}

impl NamePattern {
    fn is_match(&self, name: &str) -> bool {
        match self {
            Self::Regular(pattern) => pattern.is_match(name),
            Self::Extended(pattern) => pattern.find(name).is_some(),
        }
    }
}

fn compile_pattern(pattern: &str) -> io::Result<NamePattern> {
    // Pattern.CASE_INSENSITIVE uses ASCII folding by default. Preserve this
    // for ordinary rules. Lookaround and case-insensitive backreferences need
    // the ECMAScript matcher already used by the script engine.
    if let Ok(pattern) = regex::RegexBuilder::new(pattern)
        .case_insensitive(true)
        .unicode(false)
        .build()
    {
        return Ok(NamePattern::Regular(pattern));
    }
    regress::Regex::with_flags(pattern, "i")
        .map(NamePattern::Extended)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err.to_string()))
}

#[cfg(test)]
mod name_pattern_tests {
    use super::*;

    #[test]
    fn name_bans_accept_java_lookahead_and_case_insensitive_matching() {
        let mut admin = Administration::load(&Settings::new()).unwrap();
        admin.add_name_ban("(?=.*admin)(?=.*bad).*").unwrap();
        assert!(admin.is_name_banned("Bad Administrator").unwrap());
        assert!(!admin.is_name_banned("good administrator").unwrap());
    }

    #[test]
    fn name_bans_accept_java_capture_backreferences() {
        let mut admin = Administration::load(&Settings::new()).unwrap();
        admin.add_name_ban(r"^(\w+)\s+\1$").unwrap();
        assert!(admin.is_name_banned("Echo echo").unwrap());
        assert!(!admin.is_name_banned("Echo other").unwrap());
    }

    #[test]
    fn ordinary_rules_search_whole_names_with_java_ascii_case_folding() {
        let mut admin = Administration::load(&Settings::new()).unwrap();
        admin.add_name_ban("bad.*name").unwrap();
        assert!(admin.is_name_banned("prefix BAD-name!").unwrap());
        assert!(admin.is_name_banned("BAD中文name").unwrap());
        assert!(!admin.is_name_banned("good-name").unwrap());
        admin.add_name_ban("Ä").unwrap();
        assert!(admin.is_name_banned("Ä").unwrap());
        assert!(!admin.is_name_banned("ä").unwrap());
        assert!(admin.add_name_ban("(").is_err());
        assert_eq!(admin.banned_names.len(), 2);
    }

    #[test]
    fn load_keeps_valid_java_patterns_and_skips_invalid_persisted_patterns() {
        let mut settings = Settings::new();
        settings
            .put_json(
                "banned-names",
                &vec![
                    "(?=.*admin)".to_owned(),
                    r"(\w+)\s+\1".to_owned(),
                    "(".to_owned(),
                ],
            )
            .unwrap();
        let admin = Administration::load(&settings).unwrap();
        assert_eq!(admin.banned_names.len(), 2);
        assert!(admin.is_name_banned("administrator").unwrap());
        assert!(admin.is_name_banned("Echo echo").unwrap());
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
    pub payload: Option<&'a crate::world::blocks::payloads::Payload>,
    pub plans: Option<&'a [i32]>,
    pub unit_ids: Option<&'a [i32]>,
    pub unit_command: Option<crate::ContentId>,
    pub building_positions: Option<&'a [i32]>,
    pub ping_text: Option<&'a str>,
    pub ping_x: f32,
    pub ping_y: f32,
}

impl<'a> PlayerAction<'a> {
    pub fn new(player: Option<EntityId>, action_type: ActionType) -> Self {
        Self {
            player,
            action_type,
            tile: None,
            block: None,
            rotation: 0,
            config: None,
            item: None,
            item_amount: 0,
            unit: None,
            payload: None,
            plans: None,
            unit_ids: None,
            unit_command: None,
            building_positions: None,
            ping_text: None,
            ping_x: 0.0,
            ping_y: 0.0,
        }
    }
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
