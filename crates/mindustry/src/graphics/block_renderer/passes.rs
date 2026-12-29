// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
use super::{
    Block, BlockRenderer, Building, DrawList, Layer, Lod, Rand, RegionSource, Rules, World,
};
use crate::{
    TeamId,
    entities::UnitWorld,
    world::{
        BuildingRef,
        blocks::{
            defense::runtime::DefenseRuntime,
            distribution::{
                payload_render::PayloadDrawPhase,
                runtime::{LogisticsRuntime, LogisticsState},
            },
        },
    },
};

impl BlockRenderer {
    pub fn recache_building(&mut self, building: &Building, block: &Block) {
        if let Some(index) = &mut self.index {
            index.recache(
                building.tile_x(),
                building.tile_y(),
                block.building_cache_layer,
            );
        }
    }

    /// A world building's cached and dynamic passes dispatch to the same
    /// canonical subclass state. Only a carried building uses payloadDraw.
    pub(super) fn draw_logistics(
        world: &World,
        units: &UnitWorld,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
        laser_opacity: f32,
        bridge_opacity: f32,
        phase: PayloadDrawPhase,
    ) -> bool {
        let Some(definition) = world.logistics.definition(&building.block) else {
            return false;
        };
        let state = world.logistics.states.get_ref(&building.reference).unwrap();
        draw.z = Layer::BLOCK;
        LogisticsRuntime::draw_bridge_state(
            world,
            building,
            &definition,
            state,
            regions,
            draw,
            lod,
            bridge_opacity,
            phase,
        ) || LogisticsRuntime::draw_power_state(
            world,
            units,
            building,
            &definition,
            state,
            regions,
            draw,
            random,
            lod,
            laser_opacity,
            phase,
            false,
        )
    }

    /// CacheBatch is submitted before dynamic blocks, but a discovery in the
    /// dynamic/extra passes can still invalidate its chunk before the flush.
    pub(super) fn draw_cached(
        &mut self,
        world: &World,
        units: &UnitWorld,
        regions: &impl RegionSource,
        rules: &Rules,
        editor: bool,
        animate_shields: bool,
        player_team: TeamId,
        visible: &impl Fn(&World, &Building) -> bool,
    ) -> DrawList {
        self.index
            .as_mut()
            .unwrap()
            .draw_chunks(world, player_team, |tile, draw| {
                let Some(id) = tile.build_id() else {
                    Self::draw_default_tile(world, tile, regions, draw);
                    return;
                };
                let building = &world.buildings[&id];
                if !visible(world, building) && !building.was_visible {
                    return;
                }
                let handled = DefenseRuntime::draw_building(
                    world,
                    units,
                    building,
                    regions,
                    draw,
                    &mut self.random,
                    self.lod,
                    rules,
                    editor,
                    animate_shields,
                ) || Self::draw_logistics(
                    world,
                    units,
                    building,
                    regions,
                    draw,
                    &mut self.random,
                    &self.lod,
                    self.laser_opacity,
                    self.bridge_opacity,
                    PayloadDrawPhase::Cached,
                );
                if !handled {
                    Self::draw_default_tile(world, tile, regions, draw);
                }
                draw.reset();
                let block = world.resolve_block(&building.block);
                if building.team != player_team
                    && block.draw_team_overlay
                    && world.defense.draws_team(building) != Some(false)
                {
                    draw.z = Layer::BLOCK;
                    Self::draw_team(building, block, regions, draw);
                }
            })
    }

    pub(super) fn draw_building_overlays(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        reference: &BuildingRef,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        player_team: TeamId,
        now_visible: bool,
        dynamic: bool,
    ) {
        let discovered = if now_visible {
            let building = world.resolve_building_ref_mut(units, reference, None);
            building.visible_flags |= 1i64.wrapping_shl(u32::from(player_team));
            !std::mem::replace(&mut building.was_visible, true)
        } else {
            false
        };
        let building = world.resolve_building_ref(units, reference, None);
        let block = world.resolve_block(&building.block);
        if discovered {
            self.update_shadow(building, block);
            self.discovered_tiles.push(building.tile);
            if block.draw_cached {
                self.recache_building(building, block);
            }
        }
        if building.health < building.max_health
            && world
                .defense
                .draws_cracks(building)
                .unwrap_or(block.draw_cracks)
            && !world.production.draws_own_cracks(&building.block)
        {
            draw.z = match world.logistics.states.get_ref(reference) {
                Some(LogisticsState::Conveyor(_) | LogisticsState::StackConveyor(_)) => {
                    Layer::BLOCK - 0.15
                }
                _ => Layer::BLOCK_CRACKS,
            };
            Self::draw_cracks(building, block, regions, draw);
        }
        if dynamic
            && building.team != player_team
            && block.draw_team_overlay
            && world.defense.draws_team(building) != Some(false)
        {
            draw.z = Layer::BLOCK;
            Self::draw_team(building, block, regions, draw);
        }
    }
}
