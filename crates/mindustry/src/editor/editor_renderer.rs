// Source: core/src/mindustry/editor/EditorRenderer.java
// Source: core/src/mindustry/graphics/BlockRenderer.java (updateShadows, processShadows)
// Source: core/assets/shaders/darkness.frag
use super::{MapEditor, editor_sprite_cache::EditorSpriteCache};
use crate::{
    TeamId,
    arc::{
        graphics::Color,
        math::{Mat, Point2},
    },
    core::World,
    game::Team,
    graphics::{
        FloorRenderer, Viewport,
        cache_layer::CacheLayer,
        draw::{DrawList, RegionSource},
    },
    ui::element::Bounds,
    world::{TILE_SIZE, Tile},
};
use std::collections::{BTreeMap, BTreeSet};

const CHUNK_SIZE: i32 = 60;
const PACK_PAD: f32 = TILE_SIZE * 10.0;
pub const SHADOW_REGION: &str = "editor-shadow-buffer";

#[derive(Default)]
pub struct EditorRenderer {
    floor: FloorRenderer,
    chunks: BTreeMap<(i32, i32), EditorSpriteCache>,
    size: [i32; 2],
    terrain: bool,
    buildings: bool,
    shadow_pixels: Vec<u8>,
    publish_shadows: bool,
    pub frame_id: u64,
    pub fog: bool,
    pub team: TeamId,
}

impl EditorRenderer {
    fn recache_chunk(&mut self, world: &World, regions: &impl RegionSource, cx: i32, cy: i32) {
        self.chunks.remove(&(cx, cy));
        let mut cache = EditorSpriteCache::new(
            PACK_PAD,
            world.width() as f32 * TILE_SIZE + PACK_PAD * 2.0,
            world.height() as f32 * TILE_SIZE + PACK_PAD * 2.0,
        );
        let mut tiles = Vec::new();
        for x in cx * CHUNK_SIZE..((cx + 1) * CHUNK_SIZE).min(world.width()) {
            for y in cy * CHUNK_SIZE..((cy + 1) * CHUNK_SIZE).min(world.height()) {
                let tile = world.raw_tile(x, y);
                let block = world.resolve_block(&tile.block);
                if block.is_air() || block.cache_layer != CacheLayer::NORMAL {
                    continue;
                }
                let build = world.build(x, y);
                if build.is_none_or(|build| build.tile_ref() == &tile.object_ref()) {
                    tiles.push((tile, block, build));
                }
            }
        }
        tiles.sort_by_key(|(_, block, _)| !block.synthetic());
        let border = regions.region("block-border");
        for (tile, block, build) in tiles {
            let icon = block.content.full_icon.as_ref().unwrap();
            let origin = [
                icon.width * icon.scale / 2.0,
                icon.height * icon.scale / 2.0,
            ];
            let lower_left = [
                tile.worldx() + block.offset - origin[0],
                tile.worldy() + block.offset - origin[1],
            ];
            let rotation = if block.rotate && block.rotate_draw_editor {
                build.map_or(0.0, |build| build.rotation as f32 * 90.0)
            } else {
                0.0
            };
            cache.draw(icon, lower_left, origin, rotation, Color::WHITE);
            if let Some(build) = build {
                cache.draw(
                    &border,
                    lower_left,
                    [0.0, 0.0],
                    0.0,
                    Team::get(build.team as i32).color,
                );
            }
        }
        if !cache.is_empty() {
            self.chunks.insert((cx, cy), cache);
        }
    }

    fn update_shadow(&mut self, world: &World, tile: &Tile) {
        let block = world.resolve_block(&tile.block);
        let visible = block.has_shadow
            && if block.is_static() {
                self.terrain
            } else {
                self.buildings
            }
            && (!self.fog
                || world
                    .build(tile.x as i32, tile.y as i32)
                    .is_none_or(|build| {
                        build.was_visible
                            || build.team == self.team
                            || build.visible_flags & 1i64.wrapping_shl(self.team as u32) != 0
                    }));
        // The darkness shader turns the linear-filtered red channel into
        // black with alpha 1 - red. Store that result in the uploaded texture.
        let row = world.height() - 1 - tile.y as i32;
        let offset = (row * world.width() + tile.x as i32) as usize * 4;
        self.shadow_pixels[offset + 3] = if visible {
            255 - ((1.0 - 0.71) * 255.0) as u8
        } else {
            0
        };
        self.publish_shadows = true;
    }

    pub fn take_shadow_update(&mut self) -> Option<(u32, u32, &[u8])> {
        std::mem::take(&mut self.publish_shadows).then_some((
            self.size[0] as u32,
            self.size[1] as u32,
            &self.shadow_pixels,
        ))
    }

    fn update(
        &mut self,
        editor: &mut MapEditor,
        world: &World,
        regions: &impl RegionSource,
    ) -> bool {
        let invalid = &mut editor.invalidations;
        let resized =
            invalid.resized.take().is_some() || self.size != [world.width(), world.height()];
        let reload_terrain = resized || editor.show_terrain != self.terrain;
        let reload_shadows = reload_terrain || editor.show_buildings != self.buildings;
        self.terrain = editor.show_terrain;
        self.buildings = editor.show_buildings;
        if resized {
            self.size = [world.width(), world.height()];
            self.chunks.clear();
            self.shadow_pixels
                .resize((world.width() * world.height()) as usize * 4, 0);
            for cx in 0..(world.width() + CHUNK_SIZE - 1) / CHUNK_SIZE {
                for cy in 0..(world.height() + CHUNK_SIZE - 1) / CHUNK_SIZE {
                    self.recache_chunk(world, regions, cx, cy);
                }
            }
            invalid.block_tiles.clear();
        }
        if reload_terrain {
            self.floor.reload(world, regions, !self.terrain);
            invalid.static_tiles.clear();
        }
        if reload_shadows {
            for tile in &world.tiles {
                self.update_shadow(world, tile);
            }
        }
        if self.frame_id % 2 != 0 {
            return false;
        }
        let mut chunks = BTreeSet::new();
        for pos in std::mem::take(&mut invalid.block_tiles) {
            let Point2 { x, y } = Point2::unpack(pos);
            chunks.insert((x / CHUNK_SIZE, y / CHUNK_SIZE));
            self.update_shadow(world, world.raw_tile(x, y));
        }
        for (cx, cy) in chunks {
            self.recache_chunk(world, regions, cx, cy);
        }
        let changed = !invalid.static_tiles.is_empty();
        for pos in std::mem::take(&mut invalid.static_tiles) {
            let Point2 { x, y } = Point2::unpack(pos);
            for (dx, dy) in [(0, 0), (-1, 0), (0, -1), (1, 0), (0, 1)] {
                if world.tiles.in_bounds(x + dx, y + dy) {
                    self.floor.recache_tile(x + dx, y + dy);
                }
            }
        }
        changed
    }

    pub fn draw(
        &mut self,
        editor: &mut MapEditor,
        world: &World,
        regions: &impl RegionSource,
        list: &mut DrawList,
        bounds: Bounds,
    ) {
        let changed = self.update(editor, world, regions);
        let width = world.width() as f32 * TILE_SIZE;
        let height = world.height() as f32 * TILE_SIZE;
        let view = Viewport {
            x: width / 2.0,
            y: height / 2.0,
            width,
            height,
        };
        let sx = bounds.width / width;
        let sy = bounds.height / height;
        let mut map = Mat::new();
        map.set_affine(
            sx,
            0.0,
            bounds.x + TILE_SIZE / 2.0 * sx,
            0.0,
            sy,
            bounds.y + TILE_SIZE / 2.0 * sy,
        );
        list.push_transform(map);
        let start = list.commands.len();
        if editor.show_floor || changed {
            self.floor
                .draw_floor(world, regions, view, list, changed, !self.terrain);
            if !editor.show_floor {
                list.commands.truncate(start);
            }
        }
        list.reset();
        list.sprite(
            SHADOW_REGION,
            (width - TILE_SIZE) / 2.0,
            (height - TILE_SIZE) / 2.0,
            width,
            height,
            0.0,
        );
        if self.terrain {
            self.floor.draw_walls(view, list);
        }
        // FloorRenderer stores world-space batches. In the editor they are
        // clipped UI children, not world Z layers or animated water passes.
        for command in &mut list.commands[start..] {
            if command.cache_layer.is_some() {
                command.z = list.z;
                command.cache_layer = None;
                command.transform.mul_left(&list.transform);
            }
        }
        if self.buildings {
            for mesh in self.chunks.values() {
                mesh.render(list);
            }
        }
        list.pop_transform();
    }
}
