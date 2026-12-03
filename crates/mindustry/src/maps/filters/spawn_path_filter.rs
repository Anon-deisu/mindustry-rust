// Source: core/src/mindustry/maps/filters/SpawnPathFilter.java
use crate::{
    ContentId, TeamId,
    ai::Astar,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
};

#[derive(Clone, Debug)]
pub struct SpawnPathFilter {
    pub radius: i32,
    pub block: ContentId,
}
impl Default for SpawnPathFilter {
    fn default() -> Self {
        Self {
            radius: 3,
            block: 0,
        }
    }
}

impl SpawnPathFilter {
    pub fn is_post(&self) -> bool {
        true
    }
    pub fn apply(
        &self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,

        spawn: ContentId,
        wave_team: TeamId,
        is_core: impl Fn(ContentId) -> bool,
    ) -> std::io::Result<()> {
        let mut cores = Vec::new();
        let mut spawns = Vec::new();
        for tile in &world.tiles {
            let coordinates = (tile.x as i32, tile.y as i32);
            if tile.overlay == spawn {
                spawns.push(coordinates);
            }
            if is_core(tile.block)
                && world
                    .build(coordinates.0, coordinates.1)
                    .map_or(0, |build| build.team)
                    != wave_team
            {
                cores.push(coordinates);
            }
        }
        let mut astar = Astar::default();
        for core in cores {
            for &spawn in &spawns {
                let path: Vec<_> = astar
                    .pathfind(
                        &world.tiles,
                        core,
                        spawn,
                        |_, tile| {
                            if world.solid(tile.x as i32, tile.y as i32) {
                                100.0
                            } else {
                                1.0
                            }
                        },
                        |tile| !world.floors[&tile.floor].is_deep(),
                    )
                    .into_iter()
                    .map(|tile| (tile.x as i32, tile.y as i32))
                    .collect();
                for (tx, ty) in path {
                    for x in -self.radius..=self.radius {
                        for y in -self.radius..=self.radius {
                            let (wx, wy) = (tx + x, ty + y);
                            if world.tiles.in_bounds(wx, wy)
                                && (x * x + y * y) < self.radius * self.radius
                            {
                                if !world.blocks[world.tiles.getn(wx, wy).block as usize]
                                    .synthetic()
                                {
                                    world.set_block_static(
                                        wx, wy, self.block, combat, access, frame,
                                    )?;
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
