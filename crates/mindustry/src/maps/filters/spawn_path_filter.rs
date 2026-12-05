// Source: core/src/mindustry/maps/filters/SpawnPathFilter.java
use crate::{
    TeamId,
    ai::Astar,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
};

#[derive(Clone, Debug)]
pub struct SpawnPathFilter {
    pub radius: i32,
    pub block: ContentRef,
}
impl SpawnPathFilter {
    pub fn new(block: ContentRef) -> Self {
        Self { radius: 3, block }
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

        spawn: &ContentRef,
        wave_team: TeamId,
        is_core: impl Fn(&ContentRef) -> bool,
    ) -> std::io::Result<()> {
        let mut cores = Vec::new();
        let mut spawns = Vec::new();
        for tile in &world.tiles {
            if &tile.overlay == spawn {
                spawns.push(tile.object_ref());
            }
            if is_core(&tile.block)
                && tile
                    .build
                    .as_ref()
                    .map_or(crate::game::team::DERELICT, |reference| {
                        world
                            .resolve_building_ref(access.world, reference, None)
                            .team
                    })
                    != wave_team
            {
                cores.push(tile.object_ref());
            }
        }
        let mut astar = Astar::default();
        for core in cores {
            for spawn in &spawns {
                let path: Vec<_> = astar
                    .pathfind(
                        &world.tiles,
                        (core.x(), core.y()),
                        (spawn.x(), spawn.y()),
                        |_, tile| {
                            if world.solid(tile.x as i32, tile.y as i32) {
                                100.0
                            } else {
                                1.0
                            }
                        },
                        |tile| !world.floor(&tile.floor).unwrap().is_deep(),
                    )
                    .into_iter()
                    .map(|tile| tile.object_ref())
                    .collect();
                for tile in path {
                    for x in -self.radius..=self.radius {
                        for y in -self.radius..=self.radius {
                            let (wx, wy) = (tile.x() + x, tile.y() + y);
                            if world.tiles.in_bounds(wx, wy)
                                && (x * x + y * y) < self.radius * self.radius
                            {
                                let other = world.tiles.getn(wx, wy);
                                if !world.resolve_block(&other.block).synthetic() {
                                    let original_tile = other.object_ref();
                                    world.set_block_on_tile(
                                        &original_tile,
                                        self.block.clone(),
                                        crate::game::team::DERELICT,
                                        0,
                                        combat,
                                        access,
                                        frame,
                                        None,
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
