// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/graphics/BlockRenderer.java
use crate::{
    arc::math::Rand,
    core::World,
    entities::UnitWorld,
    game::{Rules, fog_control::FogControl},
    world::{BuildingRef, TileRef, blocks::{
        defense::{runtime::DefenseRuntime, target_dummy::TargetDummyDisplay},
        distribution::{runtime::LogisticsRuntime, payload_render::PayloadDrawPhase},
    }},
};
use crate::graphics::{BlockRenderer, DrawList, Lod, building_cache::CacheUpload, draw::RegionSource};

pub struct BuildingDrawContext<'a> {
    pub fog: &'a FogControl,
    pub campaign: bool,
    pub rules: &'a Rules,
    pub editor: bool,
    pub animate_shields: bool,
    pub delta: f32,
    pub paused: bool,
    pub laser_opacity: f32,
    pub bridge_opacity: f32,
    pub ui_scale: f32,
    pub display: &'a dyn TargetDummyDisplay,
}

/// The native batch consumes the same original building and its GPU state.
/// This extends atlas lookup only at the two operations which own native data.
pub trait BlockGraphics: RegionSource {
    fn upload_building_caches(&mut self, uploads: &[CacheUpload]) -> Result<(), String>;
    fn draw_logic_building(
        &mut self, world: &mut World, units: &mut UnitWorld,
        building: &BuildingRef, draw: &mut DrawList,
    ) -> Result<(), String>;
}

impl BlockRenderer {
    pub fn recache_building(&mut self, layer: crate::graphics::building_cache_layer::BuildingCacheLayer, tile: &TileRef) {
        self.building_cache.recache(layer, tile);
    }
    pub fn update_shadow_tile(&mut self, tile: &TileRef) {
        self.shadows.borrow_mut().update_shadow_tile(Some(tile.clone()));
    }
    pub fn update_shadow(&mut self, world: &World, building: &crate::world::Building) {
        self.shadows.borrow_mut().update_shadow(world, building);
    }
    pub fn new_game(&mut self, world: &World, rules: &Rules, darkness: impl Fn(&World, i32, i32) -> f32) -> std::io::Result<bool> {
        self.shadows.borrow_mut().new_game(world, rules, darkness)
    }
    pub fn recache_wall(&mut self, world: &World, tile: &TileRef, mut update_minimap: impl FnMut(TileRef)) {
        let floor = &mut self.floor;
        self.shadows.borrow_mut().recache_wall(world, tile, |tile| {
            floor.recache_tile(tile.x(), tile.y());
            update_minimap(tile);
        });
    }
    pub fn check_changes(&mut self, world: &mut World) { self.shadows.borrow().check_changes(world); }
    pub fn cached_batches(&self, layer: usize) -> &[crate::graphics::building_cache::CacheBatchDraw] {
        self.building_cache.draw_batches(layer)
    }
    pub fn prepare_block_mask(
        &mut self, kind: crate::graphics::block_shadow::BlockMaskKind,
        world: &World, units: &UnitWorld, rules: &Rules,
        darkness: &dyn Fn(&World, i32, i32) -> f32,
    ) -> Vec<crate::graphics::block_shadow::BlockMaskUpdate> {
        match kind {
            crate::graphics::block_shadow::BlockMaskKind::Shadows => self.shadows.borrow_mut().prepare_shadows(world, units, rules, false, false),
            crate::graphics::block_shadow::BlockMaskKind::Darkness => self.shadows.borrow_mut().prepare_darkness(world, darkness),
        }
    }
    pub fn block_mask_quad(&self, view: crate::graphics::Viewport) -> crate::graphics::block_shadow::BlockMaskQuad {
        self.shadows.borrow().quad(view)
    }
    pub(crate) fn draw_building_pass<R: BlockGraphics>(
        world: &mut World, units: &mut UnitWorld, reference: &BuildingRef,
        regions: &mut R, draw: &mut DrawList, random: &mut Rand, lod: Lod,
        phase: PayloadDrawPhase, context: &BuildingDrawContext<'_>,
        payload_draw: &mut impl FnMut(&mut World, &mut UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
    ) -> Result<(), String> {
        if DefenseRuntime::draw_world_phase(world, units, reference, regions, draw, random, lod, phase, context)
            || LogisticsRuntime::draw_world_phase(world, units, reference, regions, draw, random, lod, phase, context)
        {
            return Ok(());
        }
        let building = world.resolve_building_ref(units, reference, None);
        if world.payloads.definitions.contains_key(&building.block.object_id()) {
            draw.defer_payload_holder(reference);
            return payload_draw(world, units, regions, random, draw);
        }
        if world.processors.handles_building_draw(&building.block)
            || matches!(world.processors.definitions.get(&building.block.object_id()).map(|definition| definition.borrow()).as_deref(),
                Some(crate::world::blocks::logic::runtime::LogicDefinition::Display(_)))
        {
            return regions.draw_logic_building(world, units, reference, draw);
        }
        let building = world.resolve_building_ref(units, reference, None);
        if let Some(state) = world.construction.states.get(&building.id) {
            let icons = Self::generated_icons(world, &state.current, regions);
            if world.construction.draw(world, building, regions, &icons, draw) { return Ok(()); }
        }
        if world.cargo.definitions.contains_key(&building.block.object_id()) {
            let state = world.cargo.state_ref(reference);
            crate::world::blocks::units::cargo_render::draw(world, building, &state, units, regions, draw);
            return Ok(());
        }
        if world.production.draw(world, building, regions, draw, random, &lod) { return Ok(()); }
        Self::draw_building_default(building, world.resolve_block(&building.block), regions, draw);
        Ok(())
    }

    pub fn prepare_building_cache<R: BlockGraphics>(
        &mut self, world: &mut World, units: &mut UnitWorld, regions: &mut R,
        fog: &FogControl, campaign: bool, team: crate::TeamId,
        context: &BuildingDrawContext<'_>, refresh_dirty: bool,
        payload_draw: &mut impl FnMut(&mut World, &mut UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
    ) -> Result<(), String> {
        let tree = &self.block_cached_tree;
        let lod = self.lod;
        let random = &mut self.random;
        let mut draw_chunk = |layer: usize, cx: i32, cy: i32| {
            let mut tiles: Vec<TileRef> = Vec::new();
            let size = Self::CHUNK_SIZE as f32 * crate::world::TILE_SIZE;
            tree.intersect_into(
                crate::arc::math::geom::Rect::new(cx as f32 * size, cy as f32 * size, size, size),
                &mut |tile| Self::block_hitbox(world, tile), &mut tiles,
            );
            let mut draw = DrawList::new();
            for reference in tiles {
                let tile = world.resolve_tile(&reference);
                let block = world.resolve_block(&tile.block);
                if (tile.x as i32) < cx * Self::CHUNK_SIZE || tile.x as i32 >= (cx + 1) * Self::CHUNK_SIZE
                    || (tile.y as i32) < cy * Self::CHUNK_SIZE || tile.y as i32 >= (cy + 1) * Self::CHUNK_SIZE
                    || !block.draw_cached || block.building_cache_layer as usize != layer { continue; }
                let building = tile.build.clone();
                let visible = building.as_ref().is_none_or(|reference| {
                    let build = world.resolve_building_ref(units, reference, None);
                    !world.defense.in_fog_to(build, team).unwrap_or_else(|| fog.building_in_fog(build, team, world, context.rules, campaign))
                        || build.was_visible
                });
                if !visible { continue; }
                if let Some(building) = building.as_ref() {
                    Self::draw_building_pass(world, units, building, regions, &mut draw, random, lod,
                        PayloadDrawPhase::Cached, context, payload_draw)?;
                } else {
                    // Block.drawBaseCached does not dispatch the environment's
                    // drawBase override when the Tile has no Building.
                    let tile = world.resolve_tile(&reference);
                    let block = world.resolve_block(&tile.block);
                    let name = if block.variants == 0 { block.name.clone() }
                        else { format!("{}{}", block.name, super::variant(tile, block) + 1) };
                    super::sprite(regions, &mut draw, &name, tile.drawx(block), tile.drawy(block), 0.0);
                }
                draw.reset();
                draw.z = crate::graphics::Layer::BLOCK;
                if let Some(building) = building.as_ref() {
                    let build = world.resolve_building_ref(units, building, None);
                    let block = world.resolve_block(&build.block);
                    if build.team != team && block.draw_team_overlay {
                        Self::draw_team(build, block, regions, &mut draw);
                        draw.z = crate::graphics::Layer::BLOCK;
                    }
                }
                draw.reset();
            }
            Ok::<_, String>(draw)
        };
        let uploads = if refresh_dirty {
            self.building_cache.refresh_dirty(team, &mut draw_chunk)?
        } else {
            self.building_cache.prepare(team, &mut draw_chunk)?
        };
        regions.upload_building_caches(&uploads)
    }
}
