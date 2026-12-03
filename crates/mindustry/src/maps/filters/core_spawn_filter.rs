// Source: core/src/mindustry/maps/filters/CoreSpawnFilter.java
use crate::{
    ContentId, TeamId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
};

#[derive(Clone, Debug)]
pub struct CoreSpawnFilter {
    pub amount: i32,
}
impl Default for CoreSpawnFilter {
    fn default() -> Self {
        Self { amount: 1 }
    }
}

impl CoreSpawnFilter {
    pub fn is_post(&self) -> bool {
        true
    }
    pub fn apply(
        &self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,

        default_team: TeamId,
        is_core: impl Fn(ContentId) -> bool,
    ) -> std::io::Result<()> {
        let mut spawns: Vec<_> = world
            .tiles
            .iter()
            .filter(|tile| {
                world
                    .build(tile.x as i32, tile.y as i32)
                    .is_some_and(|building| {
                        building.team == default_team
                            && building.tile == tile.pos()
                            && is_core(tile.block)
                    })
            })
            .map(|tile| tile.pos())
            .collect();
        for index in (0..spawns.len()).rev() {
            let other = world.rng.next_int_bound(index as i32 + 1) as usize;
            spawns.swap(index, other);
        }
        let used = (spawns.len() as i32).min(self.amount);
        for index in used..spawns.len() as i32 {
            let position = spawns[index as usize];
            world.set_block_static(
                (position >> 16) as i16 as i32,
                position as i16 as i32,
                0,
                combat,
                access,
                frame,
            )?;
        }
        Ok(())
    }
}
