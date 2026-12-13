// Source: core/src/mindustry/game/CampaignStats.java
use crate::{ContentId, ctype::ContentRef};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct CampaignStats {
    pub enemy_units_destroyed: HashMap<ContentId, i32>,
    pub enemy_buildings_destroyed: HashMap<ContentRef, i32>,
    pub units_produced: HashMap<ContentId, i32>,
    pub units_destroyed: HashMap<ContentId, i32>,
    pub buildings_built: HashMap<ContentRef, i32>,
    pub buildings_deconstructed: HashMap<ContentRef, i32>,
    pub buildings_destroyed: HashMap<ContentRef, i32>,
    pub playtime: i64,
    pub sectors_lost: i32,
    pub sectors_captured: i32,
    pub waves_lasted: i32,
}
