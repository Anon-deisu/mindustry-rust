// Source: core/src/mindustry/world/WorldParams.java
use crate::TilePosition;

#[derive(Clone, Copy, Debug)]
pub struct WorldParams {
    pub seed_offset: i32,
    pub save_info: bool,
    pub core_position_override: TilePosition,
}
impl Default for WorldParams {
    fn default() -> Self {
        Self {
            seed_offset: 0,
            save_info: true,
            core_position_override: 0,
        }
    }
}
