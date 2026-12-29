// Source: core/src/mindustry/world/blocks/environment/Floor.java
// Source: core/src/mindustry/world/blocks/environment/SteamVent.java
use super::{
    AirBlock, CharacterOverlay, Cliff, ColoredFloor, ColoredWall, EmptyFloor, Floor, OreBlock,
    OverlayFloor, Prop, RemoveOre, RemoveWall, RuneOverlay, SeaBush, Seaweed, ShallowLiquid,
    SpawnBlock, StaticProp, StaticTree, StaticWall, SteamVent, TallBlock, TiledFloor, TiledWall,
    TreeBlock, WobbleProp,
};
use crate::{
    arc::graphics::Color,
    core::World,
    ctype::ContentRef,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, Definition, Tile, TileRef},
};
use std::{
    cell::{Ref, RefMut},
    collections::BTreeMap,
};

/// One concrete configuration, including its inherited non-Block fields.
/// The inherited Block body is owned only by World.blocks.
#[derive(Debug)]
pub enum EnvironmentBlock {
    Air(AirBlock),
    Floor(Floor),
    EmptyFloor(EmptyFloor),
    OverlayFloor(OverlayFloor),
    OreBlock(OreBlock),
    SpawnBlock(SpawnBlock),
    Prop(Prop),
    StaticProp(StaticProp),
    StaticWall(StaticWall),
    CharacterOverlay(CharacterOverlay),
    RuneOverlay(RuneOverlay),
    Cliff(Cliff),
    RemoveOre(RemoveOre),
    RemoveWall(RemoveWall),
    SeaBush(SeaBush),
    Seaweed(Seaweed),
    StaticTree(StaticTree),
    TallBlock(TallBlock),
    TreeBlock(TreeBlock),
    WobbleProp(WobbleProp),
    ShallowLiquid(ShallowLiquid),
    ColoredFloor(ColoredFloor),
    ColoredWall(ColoredWall),
    TiledFloor(TiledFloor),
    TiledWall(TiledWall),
    SteamVent(SteamVent),
}
impl EnvironmentBlock {
    pub fn floor(&self) -> Option<&Floor> {
        Some(match self {
            Self::Air(v) => &v.floor,
            Self::Floor(v) => v,
            Self::EmptyFloor(v) => &v.floor,
            Self::OverlayFloor(v) => &v.floor,
            Self::OreBlock(v) => &v.overlay.floor,
            Self::SpawnBlock(v) => &v.overlay.floor,
            Self::CharacterOverlay(v) => &v.overlay.floor,
            Self::RuneOverlay(v) => &v.overlay.floor,
            Self::RemoveOre(v) => &v.overlay.floor,
            Self::ShallowLiquid(v) => &v.floor,
            Self::ColoredFloor(v) => &v.floor,
            Self::TiledFloor(v) => &v.floor,
            Self::SteamVent(v) => &v.floor,
            _ => return None,
        })
    }
    pub fn floor_mut(&mut self) -> Option<&mut Floor> {
        Some(match self {
            Self::Air(v) => &mut v.floor,
            Self::Floor(v) => v,
            Self::EmptyFloor(v) => &mut v.floor,
            Self::OverlayFloor(v) => &mut v.floor,
            Self::OreBlock(v) => &mut v.overlay.floor,
            Self::SpawnBlock(v) => &mut v.overlay.floor,
            Self::CharacterOverlay(v) => &mut v.overlay.floor,
            Self::RuneOverlay(v) => &mut v.overlay.floor,
            Self::RemoveOre(v) => &mut v.overlay.floor,
            Self::ShallowLiquid(v) => &mut v.floor,
            Self::ColoredFloor(v) => &mut v.floor,
            Self::TiledFloor(v) => &mut v.floor,
            Self::SteamVent(v) => &mut v.floor,
            _ => return None,
        })
    }
    pub fn static_wall(&self) -> Option<&StaticWall> {
        Some(match self {
            Self::StaticWall(v) => v,
            Self::StaticTree(v) => &v.wall,
            Self::ColoredWall(v) => &v.wall,
            Self::TiledWall(v) => &v.wall,
            _ => return None,
        })
    }
    pub fn static_wall_mut(&mut self) -> Option<&mut StaticWall> {
        Some(match self {
            Self::StaticWall(v) => v,
            Self::StaticTree(v) => &mut v.wall,
            Self::ColoredWall(v) => &mut v.wall,
            Self::TiledWall(v) => &mut v.wall,
            _ => return None,
        })
    }
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        if let Some(floor) = self.floor() {
            visitor(&floor.blend_group);
            if let Some(wall) = &floor.wall {
                visitor(wall);
            }
            if let Some(decoration) = &floor.decoration {
                visitor(decoration);
            }
        }
        match self {
            Self::ShallowLiquid(v) => {
                if let Some(reference) = &v.liquid_base {
                    visitor(reference);
                }
                if let Some(reference) = &v.floor_base {
                    visitor(reference);
                }
            }
            Self::SteamVent(v) => {
                if let Some(parent) = &v.parent {
                    visitor(parent);
                }
            }
            _ => {}
        }
    }
}

impl World {
    pub fn floor(&self, reference: &ContentRef) -> Option<Ref<'_, Floor>> {
        self.environment.floor(reference)
    }
    pub fn floor_mut(&self, reference: &ContentRef) -> Option<RefMut<'_, Floor>> {
        self.environment.floor_mut(reference)
    }
    pub fn static_wall(&self, reference: &ContentRef) -> Option<Ref<'_, StaticWall>> {
        self.environment.static_wall(reference)
    }
    pub fn static_wall_mut(&self, reference: &ContentRef) -> Option<RefMut<'_, StaticWall>> {
        self.environment.static_wall_mut(reference)
    }
}

pub struct EnvironmentEffect {
    pub effect: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub color: Color,
}
#[derive(Default)]
pub struct EnvironmentRuntime {
    pub definitions: BTreeMap<u64, Definition<EnvironmentBlock>>,
    pub recache_tiles: std::cell::RefCell<Vec<crate::TilePosition>>,
}
impl EnvironmentRuntime {
    pub fn load(&self, block: &mut Block, regions: &impl RegionSource) {
        let Some(definition) = self.definitions.get(&block.object_id()) else {
            return;
        };
        let mut definition = definition.borrow_mut();
        // AirBlock.load explicitly skips its Floor implementation.
        if matches!(&*definition, EnvironmentBlock::Air(_)) {
            return;
        }
        if let Some(floor) = definition.floor_mut() {
            let tile_size_pixels =
                (crate::world::TILE_SIZE * regions.region("scale_marker").width) as i32;
            floor.load(block, regions, tile_size_pixels);
        }
        match &mut *definition {
            EnvironmentBlock::TiledFloor(floor) => floor.sized_regions_declared = true,
            EnvironmentBlock::TiledWall(wall) => wall.sized_regions_declared = true,
            _ => {}
        }
    }
    pub fn floor(&self, reference: &ContentRef) -> Option<Ref<'_, Floor>> {
        let definition = self.definitions.get(&reference.object_id())?;
        Ref::filter_map(definition.borrow(), EnvironmentBlock::floor).ok()
    }
    pub fn floor_mut(&self, reference: &ContentRef) -> Option<RefMut<'_, Floor>> {
        let definition = self.definitions.get(&reference.object_id())?;
        RefMut::filter_map(definition.borrow_mut(), EnvironmentBlock::floor_mut).ok()
    }
    pub fn static_wall(&self, reference: &ContentRef) -> Option<Ref<'_, StaticWall>> {
        let definition = self.definitions.get(&reference.object_id())?;
        Ref::filter_map(definition.borrow(), EnvironmentBlock::static_wall).ok()
    }
    pub fn static_wall_mut(&self, reference: &ContentRef) -> Option<RefMut<'_, StaticWall>> {
        let definition = self.definitions.get(&reference.object_id())?;
        RefMut::filter_map(definition.borrow_mut(), EnvironmentBlock::static_wall_mut).ok()
    }
    pub fn take_recache_tiles(&self) -> Vec<crate::TilePosition> {
        std::mem::take(&mut *self.recache_tiles.borrow_mut())
    }
    pub fn floor_changed_render(&self, world: &World, x: i32, y: i32, headless: bool) {
        let tile = world.tiles.getn(x, y);
        if let Some(definition) = self.definitions.get(&tile.floor.object_id()) {
            if let EnvironmentBlock::TiledFloor(config) = &*definition.borrow() {
                config.floor_changed(world.resolve_block(&tile.floor), world, tile, headless);
            }
        }
    }
    pub fn block_changed_render(&self, world: &World, x: i32, y: i32, headless: bool) {
        let tile = world.tiles.getn(x, y);
        if let Some(definition) = self.definitions.get(&tile.block.object_id()) {
            if let EnvironmentBlock::TiledWall(config) = &*definition.borrow() {
                config.block_changed(world.resolve_block(&tile.block), world, tile, headless);
            }
        }
    }
    pub fn draw_floor_main(
        &self,
        world: &World,
        block: &Block,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let Some(definition) = self.definitions.get(&block.reference().object_id()) else {
            return false;
        };
        match &*definition.borrow() {
            EnvironmentBlock::TiledFloor(config) => {
                config.draw_main(block, world, tile, regions, draw)
            }
            EnvironmentBlock::SteamVent(config) => {
                config.draw_main(block, world, tile, regions, draw)
            }
            _ => return false,
        }
        true
    }
    pub fn should_index(&self, world: &World, tile: &Tile, floor: &ContentRef) -> bool {
        let Some(definition) = self.definitions.get(&floor.object_id()) else {
            return true;
        };
        match &*definition.borrow() {
            EnvironmentBlock::SteamVent(config) => {
                config.should_index(floor, &world.tiles, tile.x as i32, tile.y as i32)
            }
            _ => true,
        }
    }
    pub fn update_render(&self, world: &World, tile: &Tile, floor: &ContentRef) -> bool {
        let Some(definition) = self.definitions.get(&floor.object_id()) else {
            return false;
        };
        match &*definition.borrow() {
            EnvironmentBlock::SteamVent(config) => {
                config.update_render(floor, &world.tiles, tile.x as i32, tile.y as i32)
            }
            _ => false,
        }
    }
    /// floor is the original UpdateRenderState reference, not the Tile's current floor.
    pub fn render_update(
        &self,
        world: &World,
        tile: &Tile,
        floor: &ContentRef,
        data: &mut f32,
        delta: f32,
    ) -> Option<EnvironmentEffect> {
        let definition = self.definitions.get(&floor.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::SteamVent(config) => config
                .render_update(
                    &world.block_ref(crate::content::Blocks::AIR),
                    &world.tiles,
                    tile.x as i32,
                    tile.y as i32,
                    data,
                    delta,
                )
                .map(|(x, y)| EnvironmentEffect {
                    effect: config.effect.clone(),
                    x,
                    y,
                    rotation: 0.0,
                    color: config.effect_color,
                }),
            _ => None,
        }
    }
    pub fn floor_changed(world: &mut World, x: i32, y: i32, headless: bool) {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::floor_changed_on_tile(world, &tile, headless);
    }
    pub fn floor_changed_on_tile(world: &mut World, tile: &TileRef, headless: bool) {
        let block = world.resolve_tile(tile).floor.clone();
        Self::floor_changed_ref_on_tile(world, tile, &block, headless);
    }
    pub fn overlay_changed_on_tile(world: &mut World, tile: &TileRef, headless: bool) {
        let block = world.resolve_tile(tile).overlay.clone();
        Self::floor_changed_ref_on_tile(world, tile, &block, headless);
    }
    fn floor_changed_ref_on_tile(
        world: &mut World,
        tile: &TileRef,
        block: &ContentRef,
        headless: bool,
    ) {
        let Some(definition) = world
            .environment
            .definitions
            .get(&block.object_id())
            .cloned()
        else {
            return;
        };
        match &*definition.borrow() {
            EnvironmentBlock::ColoredFloor(config) => {
                config.floor_changed(world.resolve_tile_mut(tile));
            }
            // Tile.setFloor and EditorTile.setOverlay invoke Floor.floorChanged
            // after assignment. Keep tiled state in sync at that lifecycle
            // point; map generation remains inert while World.generating is set.
            EnvironmentBlock::TiledFloor(config) => {
                let tile_value = world.resolve_tile(tile);
                config.floor_changed(world.resolve_block(block), world, tile_value, headless);
            }
            _ => {}
        }
    }
    pub fn block_changed_on_tile(world: &mut World, tile: &TileRef, headless: bool) {
        let block = world.resolve_tile(tile).block.clone();
        let Some(definition) = world
            .environment
            .definitions
            .get(&block.object_id())
            .cloned()
        else {
            return;
        };
        match &*definition.borrow() {
            EnvironmentBlock::ColoredWall(config) => {
                config.block_changed(world.resolve_tile_mut(tile));
            }
            // Tile.setBlock invokes Block.blockChanged after changing=false.
            // Tiled walls use that callback to rebuild their adjacency state.
            EnvironmentBlock::TiledWall(config) => {
                let tile_value = world.resolve_tile(tile);
                let block = world.resolve_block(&tile_value.block);
                config.block_changed(block, world, tile_value, headless);
            }
            _ => {}
        }
    }
    pub fn is_darkened(&self, tile: &Tile) -> Option<bool> {
        let definition = self.definitions.get(&tile.block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::ColoredWall(config) => Some(config.is_darkened(tile)),
            _ => None,
        }
    }
    pub fn minimap_color(&self, tile: &Tile, block: &ContentRef) -> Option<i32> {
        let definition = self.definitions.get(&block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::ColoredFloor(config) => Some(config.minimap_color(tile)),
            EnvironmentBlock::ColoredWall(config) => Some(config.minimap_color(tile)),
            _ => None,
        }
    }
    pub fn check_floor_autotile_same(
        &self,
        world: &World,
        block: &Block,
        tile: &Tile,
        other: Option<&Tile>,
    ) -> Option<bool> {
        let definition = self.definitions.get(&block.reference().object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::ColoredFloor(config) => {
                Some(config.check_autotile_same(block, world, tile, other))
            }
            _ => None,
        }
    }
    pub fn check_wall_autotile_same(
        &self,
        block: &ContentRef,
        tile: &Tile,
        other: Option<&Tile>,
    ) -> Option<bool> {
        let definition = self.definitions.get(&block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::ColoredWall(config) => {
                Some(config.check_autotile_same(block, tile, other))
            }
            _ => None,
        }
    }
    pub fn editor_picked(world: &mut World, position: crate::TilePosition, block: &ContentRef) {
        let Some(definition) = world
            .environment
            .definitions
            .get(&block.object_id())
            .cloned()
        else {
            return;
        };
        let tile = world.tiles.getp(position).unwrap();
        let base = world.blocks.resolve_mut(block);
        match &mut *definition.borrow_mut() {
            EnvironmentBlock::ColoredFloor(config) => config.editor_picked(base, tile),
            EnvironmentBlock::ColoredWall(config) => config.editor_picked(base, tile),
            EnvironmentBlock::CharacterOverlay(config) => config.editor_picked(base, tile),
            EnvironmentBlock::RuneOverlay(config) => config.editor_picked(base, tile),
            _ => {}
        }
    }
    pub fn draws_own_shadow(&self, block: &ContentRef) -> bool {
        self.definitions
            .get(&block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    EnvironmentBlock::TreeBlock(_) | EnvironmentBlock::TallBlock(_)
                )
            })
    }
    pub fn draw(
        &self,
        world: &World,
        tile: &Tile,
        reference: &ContentRef,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let Some(definition) = self.definitions.get(&reference.object_id()) else {
            return false;
        };
        let block = world.resolve_block(reference);
        match &*definition.borrow() {
            // Cached boulders use Block.drawBaseCached, not Prop.drawBase.
            EnvironmentBlock::Prop(prop) | EnvironmentBlock::StaticProp(StaticProp { prop })
                if block.draw_dynamic =>
            {
                prop.draw_base(block, tile, regions, draw)
            }
            EnvironmentBlock::OverlayFloor(overlay)
            | EnvironmentBlock::OreBlock(OreBlock { overlay, .. })
            | EnvironmentBlock::RemoveOre(RemoveOre { overlay }) => {
                overlay.draw_base(block, tile, regions, draw)
            }
            EnvironmentBlock::SpawnBlock(spawn) => {
                if spawn.draw_in_context(tile.is_editor_tile()) {
                    spawn.overlay.draw_base(block, tile, regions, draw);
                }
            }
            EnvironmentBlock::CharacterOverlay(value) => value.draw_base(tile, regions, draw),
            EnvironmentBlock::RuneOverlay(value) => value.draw_base(block, tile, regions, draw),
            EnvironmentBlock::Cliff(value) => value.draw_base(
                block,
                tile,
                world.resolve_block(&tile.floor).map_color,
                regions,
                draw,
            ),
            EnvironmentBlock::SeaBush(value) => {
                value.draw_base(block, tile, world.time, regions, draw)
            }
            EnvironmentBlock::Seaweed(value) => {
                value.draw_base(block, tile, world.time, regions, draw)
            }
            EnvironmentBlock::StaticTree(value) => {
                value.draw_base(block, world, tile, regions, draw)
            }
            EnvironmentBlock::TallBlock(value) => value.draw_base(block, tile, regions, draw),
            EnvironmentBlock::TreeBlock(value) => {
                value.draw_base(block, tile, world.time, regions, draw)
            }
            EnvironmentBlock::WobbleProp(value) => {
                value.draw_base(block, tile, world.time, regions, draw)
            }
            EnvironmentBlock::TiledWall(value) => {
                value.draw_base(block, world, tile, regions, draw)
            }
            EnvironmentBlock::ColoredWall(value) => {
                draw.color = Color::rgba8888((tile.extra_data | 0xff) as u32);
                crate::graphics::block_renderer::BlockRenderer::draw_static_wall(
                    world,
                    block,
                    &value.wall,
                    tile,
                    regions,
                    draw,
                );
                draw.color = Color::WHITE;
            }
            EnvironmentBlock::ColoredFloor(value) => {
                draw.color = Color::rgba8888((tile.extra_data | 0xff) as u32);
                if !value.draw_smooth(block, world, tile, regions, draw) {
                    crate::graphics::floor_renderer::FloorRenderer::draw_base_inherited(
                        world,
                        block,
                        &value.floor,
                        tile,
                        regions,
                        draw,
                    );
                }
                draw.color = Color::WHITE;
            }
            _ => return false,
        }
        true
    }
    pub fn get_config(&self, tile: &Tile, block: &ContentRef) -> Option<i32> {
        let definition = self.definitions.get(&block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::CharacterOverlay(v) => Some(v.get_config(tile)),
            EnvironmentBlock::RuneOverlay(v) => Some(v.get_config(tile)),
            EnvironmentBlock::ColoredFloor(v) => Some(v.get_config(tile)),
            EnvironmentBlock::ColoredWall(v) => Some(v.get_config(tile)),
            _ => None,
        }
    }
    pub fn place_ended(
        world: &mut World,
        x: i32,
        y: i32,
        block: &ContentRef,
        rotation: i32,
        config: Option<i32>,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::place_ended_ref(
            world, block, &tile, rotation, config, combat, access, frame, None,
        )?;
        Ok(())
    }
    pub fn place_ended_ref(
        world: &mut World,
        block: &ContentRef,
        tile: &TileRef,
        rotation: i32,
        config: Option<i32>,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<bool> {
        let Some(definition) = world
            .environment
            .definitions
            .get(&block.object_id())
            .cloned()
        else {
            return Ok(false);
        };
        let operation = {
            let definition = definition.borrow();
            match &*definition {
                EnvironmentBlock::CharacterOverlay(v) => {
                    v.place_ended(world.resolve_tile_mut(tile), rotation, config);
                    0
                }
                EnvironmentBlock::RuneOverlay(v) => {
                    v.place_ended(world.resolve_tile_mut(tile), config);
                    0
                }
                EnvironmentBlock::ColoredFloor(v) => {
                    v.place_ended(world.resolve_tile_mut(tile), config);
                    0
                }
                EnvironmentBlock::ColoredWall(v) => {
                    v.place_ended(world.resolve_tile_mut(tile), config);
                    0
                }
                EnvironmentBlock::RemoveOre(_) => 1,
                EnvironmentBlock::RemoveWall(_) => 2,
                _ => 0,
            }
        };
        // Release the actual config borrow before callbacks can reach the same object.
        match operation {
            1 => RemoveOre::place_ended_on_tile(world, tile, access, frame)?,
            2 => {
                RemoveWall::place_ended_on_tile(world, tile, combat, access, frame, detached_unit)?
            }
            _ => {}
        }
        Ok(true)
    }
    pub fn can_place_on(&self, world: &World, tile: &Tile, block: &ContentRef) -> Option<bool> {
        let definition = self.definitions.get(&block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::OverlayFloor(overlay)
            | EnvironmentBlock::OreBlock(OreBlock { overlay, .. })
            | EnvironmentBlock::SpawnBlock(SpawnBlock { overlay })
            | EnvironmentBlock::CharacterOverlay(CharacterOverlay { overlay, .. })
            | EnvironmentBlock::RuneOverlay(RuneOverlay { overlay, .. }) => {
                Some(overlay.can_place_on(world.resolve_block(&tile.block).solid))
            }
            EnvironmentBlock::RemoveOre(v) => {
                Some(v.can_place_on(tile, &world.block_ref(crate::content::Blocks::AIR)))
            }
            EnvironmentBlock::RemoveWall(v) => {
                Some(v.can_place_on(tile, &world.block_ref(crate::content::Blocks::AIR)))
            }
            _ => None,
        }
    }
    /// Dispatches Block.canReplace overrides implemented by environment blocks.
    pub fn can_replace(&self, world: &World, block: &Block, other: &Block) -> Option<bool> {
        let definition = self.definitions.get(&block.reference().object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::StaticWall(config)
            | EnvironmentBlock::StaticTree(StaticTree { wall: config, .. })
            | EnvironmentBlock::ColoredWall(ColoredWall { wall: config, .. })
            | EnvironmentBlock::TiledWall(TiledWall { wall: config, .. }) => {
                Some(config.can_replace(world, block, other))
            }
            EnvironmentBlock::RemoveOre(config) => Some(config.can_replace()),
            EnvironmentBlock::RemoveWall(config) => {
                Some(config.can_replace(other, &world.block_ref(crate::content::Blocks::AIR)))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        graphics::{
            BlockRenderer, Layer,
            draw::{Primitive, TextureRegion},
            floor_renderer::FloorRenderer,
        },
        world::{BlockClass, BlockStore},
    };

    struct Regions;
    impl RegionSource for Regions {
        fn region(&self, name: &str) -> TextureRegion {
            TextureRegion::new(name, 32.0, 40.0)
        }
        fn has_region(&self, name: &str) -> bool {
            matches!(name, "cluster1" | "boulder" | "stone-edge" | "rune0")
        }
        fn is_found(&self, region: &TextureRegion) -> bool {
            self.has_region(&region.name)
        }
    }

    fn test_world() -> (World, ContentRef) {
        let mut blocks = BlockStore::new();
        let air = blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        (World::new(blocks, 0, 0), air)
    }

    fn install(
        world: &mut World,
        block: Block,
        class: BlockClass,
        definition: EnvironmentBlock,
    ) -> ContentRef {
        let reference = world.blocks.declare(block, class);
        world.environment.definitions.insert(
            reference.object_id(),
            Definition::new(reference.clone(), definition),
        );
        reference
    }

    #[test]
    fn dynamic_props_use_their_layer_but_cached_boulders_use_block_layer() {
        let (mut world, air) = test_world();
        let mut block = Block::new(1, "cluster");
        let mut prop = Prop::new(&mut block);
        prop.layer = Layer::BLOCK_PROP + 0.5;
        block.variants = 1;
        block.offset = 4.0;
        let cluster = install(
            &mut world,
            block,
            BlockClass::Prop,
            EnvironmentBlock::Prop(prop),
        );
        let mut block = Block::new(2, "boulder");
        let cached = StaticProp::new(&mut block);
        let boulder = install(
            &mut world,
            block,
            BlockClass::StaticProp,
            EnvironmentBlock::StaticProp(cached),
        );
        let mut tile = Tile::with_blocks(2, 3, air.clone(), air, cluster);
        let mut draw = DrawList::new();
        draw.z = Layer::BLOCK;
        BlockRenderer::draw_default_tile(&world, &tile, &Regions, &mut draw);
        assert_eq!(draw.commands[0].z, Layer::BLOCK_PROP + 0.5);
        assert!(matches!(
            &draw.commands[0].primitive,
            Primitive::Sprite { region, center: [16.0, 24.0], .. } if region == "cluster1"
        ));
        tile.update_block_reference(boulder);
        draw.z = Layer::BLOCK;
        BlockRenderer::draw_default_tile(&world, &tile, &Regions, &mut draw);
        assert_eq!(draw.commands[1].z, Layer::BLOCK);
    }

    #[test]
    fn wall_ore_requires_solid_and_draws_no_neighboring_floor_edges() {
        let (mut world, air) = test_world();
        let mut block = Block::new(1, "stone");
        let floor = Floor::new(&mut block, &air);
        let stone = install(
            &mut world,
            block,
            BlockClass::Floor,
            EnvironmentBlock::Floor(floor),
        );
        let mut block = Block::new(2, "ore-wall");
        let mut ore = OreBlock::new(&mut block, &air, 0, "ore", Color::WHITE);
        ore.overlay.floor.wall_ore = true;
        let ore = install(
            &mut world,
            block,
            BlockClass::OreBlock,
            EnvironmentBlock::OreBlock(ore),
        );
        let mut block = Block::new(3, "wall");
        block.solid = true;
        let wall = world.blocks.declare(block, BlockClass::Block);
        let mut tile = Tile::with_blocks(0, 0, stone.clone(), ore.clone(), air.clone());
        assert_eq!(
            world.environment.can_place_on(&world, &tile, &ore),
            Some(false)
        );
        tile.update_block_reference(wall);
        assert_eq!(
            world.environment.can_place_on(&world, &tile, &ore),
            Some(true)
        );
        world
            .resize(2, 1)
            .set(1, 0, Tile::with_blocks(1, 0, stone, air.clone(), air));
        let mut draw = DrawList::new();
        FloorRenderer::draw_base(
            &world,
            world.resolve_block(&ore),
            &world.floor(&ore).unwrap(),
            &tile,
            &Regions,
            &mut draw,
        );
        assert_eq!(draw.commands.len(), 1);
        assert!(
            matches!(&draw.commands[0].primitive, Primitive::Sprite { region, .. } if region.starts_with("ore-wall"))
        );
    }

    #[test]
    fn glyph_preview_tint_preserves_placement_opacity() {
        let air = Block::new(0, "air").reference();
        let mut block = Block::new(1, "letter");
        let mut letter = CharacterOverlay::new(&mut block, &air);
        let mut block = Block::new(2, "rune");
        let mut rune = RuneOverlay::new(&mut block, &air);
        letter.color = Color::new(0.2, 0.4, 0.6, 0.8);
        rune.color = letter.color;
        let mut draw = DrawList::new();
        draw.color.a = 0.35;
        letter.draw_plan(0.0, 0.0, 0, None, &Regions, &mut draw);
        rune.draw_plan(&block, 0.0, 0.0, None, &Regions, &mut draw);
        assert_eq!(draw.commands.len(), 2);
        for command in &draw.commands {
            assert_eq!(command.color, Color::new(0.2, 0.4, 0.6, 0.35));
        }
        assert_eq!(draw.color, Color::new(1.0, 1.0, 1.0, 0.35));
    }

    #[test]
    fn removal_preview_dims_invalid_plans_without_a_pulsing_mix() {
        use crate::{entities::units::BuildPlan, graphics::schematic_renderer::PlanRenderer};
        let (mut world, air) = test_world();
        let mut block = Block::new(1, "remove-ore");
        let remove = RemoveOre::new(&mut block, &air);
        block.full_icon = Some(Regions.region("remove-ore"));
        let mut plan = BuildPlan::new(0, 0, 0, &block);
        plan.anim_scale = 0.5;
        install(
            &mut world,
            block,
            BlockClass::RemoveOre,
            EnvironmentBlock::RemoveOre(remove),
        );
        let units = crate::entities::UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            crate::game::GameState::default().teams.unit_counts(),
            0,
        );
        let mut renderer = PlanRenderer::new(&world, &units, &Regions, Default::default(), "removal");
        let mut draw = DrawList::new();
        for valid in [true, false] {
            renderer.draw_plan(
                &plan,
                crate::input::input_handler::QueryEachable::sequence(&[&plan]),
                valid,
                0.5,
                12.0,
                &mut draw,
            );
        }
        assert_eq!(draw.commands[0].color.a, 0.5);
        assert_eq!(draw.commands[1].color.a, 0.1);
        for command in &draw.commands {
            assert_eq!(command.mix, Color::CLEAR);
            assert!(matches!(
                &command.primitive,
                Primitive::Sprite {
                    size: [4.0, 5.0],
                    ..
                }
            ));
        }
    }
}
