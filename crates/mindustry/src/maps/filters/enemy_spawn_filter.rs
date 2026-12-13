// Source: core/src/mindustry/maps/filters/EnemySpawnFilter.java
use crate::{ContentId, core::World};

#[derive(Clone, Debug)]
pub struct EnemySpawnFilter { pub amount: i32 }
impl Default for EnemySpawnFilter { fn default() -> Self { Self { amount: 1 } } }

impl EnemySpawnFilter {
    pub fn is_post(&self) -> bool { true }
    pub fn apply(&self, world: &mut World, spawn: ContentId) {
        let mut spawns: Vec<_> = world.tiles.iter().filter(|tile| tile.overlay == spawn).map(|tile| tile.pos()).collect();
        // Arc IntSeq.shuffle includes index zero, which consumes one RNG value.
        for index in (0..spawns.len()).rev() {
            let other = world.rng.next_int_bound(index as i32 + 1) as usize;
            spawns.swap(index, other);
        }
        let used = (spawns.len() as i32).min(self.amount);
        for index in used..spawns.len() as i32 {
            let position = spawns[index as usize];
            world.set_overlay((position >> 16) as i16 as i32, position as i16 as i32, 0);
        }
    }
}
