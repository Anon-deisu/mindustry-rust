// Source: core/src/mindustry/net/Host.java
use crate::game::Gamemode;

pub const DEFAULT_PORT: i32 = 6567;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub name: String,
    pub address: String,
    pub map_name: String,
    pub description: String,
    pub wave: i32,
    pub players: i32,
    pub player_limit: i32,
    pub version: i32,
    pub version_type: String,
    pub mode: Gamemode,
    pub mode_name: Option<String>,
    pub ping: i32,
    pub port: i32,
}
