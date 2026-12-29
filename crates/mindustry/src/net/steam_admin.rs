// Source: core/src/mindustry/net/SteamAdmin.java
// Source: core/src/mindustry/Vars.java (ghApi, steamBansURLs)
use crate::io::json_reader;
use serde::{Deserialize, Deserializer};
use std::collections::HashSet;

pub const CHECK_INTERVAL: f32 = 60.0 * 5.0;
pub const COMMIT_URL: &str =
    "https://api.github.com/repos/Anuken/MindustrySteamBans/commits?path=data.json&per_page=1";
pub const BAN_URLS: [&str; 2] = [
    "https://raw.githubusercontent.com/Anuken/MindustrySteamBans/master/data.json",
    "https://cdn.jsdelivr.net/gh/anuken/mindustrysteambans/data.json",
];

/// Arc Json accepts both a plain array and the ObjectSet object representation.
fn read_ids<'de, D: Deserializer<'de>>(input: D) -> Result<HashSet<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Ids {
        Array(HashSet<String>),
        Object { values: HashSet<String> },
    }
    Ok(match Ids::deserialize(input)? {
        Ids::Array(values) | Ids::Object { values } => values,
    })
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SteamAdminData {
    #[serde(deserialize_with = "read_ids")]
    bans: HashSet<String>,
    #[serde(deserialize_with = "read_ids")]
    admins: HashSet<String>,
}

#[derive(Default)]
pub struct SteamAdmin {
    data: SteamAdminData,
    pub public_host: bool,
}

impl SteamAdmin {
    pub fn load(&mut self, text: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.data = serde_json::from_value(json_reader::parse_string_values(text)?)?;
        Ok(())
    }

    pub fn is_banned(&self, address: &str) -> bool {
        self.public_host
            && address
                .strip_prefix("steam:")
                .is_some_and(|id| self.data.bans.contains(id))
    }

    pub fn is_admin(&self, address: &str) -> bool {
        address
            .strip_prefix("steam:")
            .is_some_and(|id| self.data.admins.contains(id))
    }

    /// SteamAdmin.fetch checks current players' UUIDs directly, even in a private lobby.
    pub fn banned_uuid(&self, uuid: &str) -> bool {
        self.data.bans.contains(uuid)
    }
}
