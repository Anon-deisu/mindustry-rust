// Source: core/src/mindustry/graphics/BlockRenderer.java (drawBlocks lightview)
use mindustry::{
    core::World,
    entities::UnitWorld,
    graphics::{BlockRenderer, DrawList, Lod, draw::RegionSource,
        light_renderer::{LightRenderer, Lighting}},
};

/// Light requests produced earlier in this draw keep their submission order;
/// each original Tile in lightview then invokes its current Building.drawLight.
pub fn draw(
    world: &mut World,
    units: &mut UnitWorld,
    blocks: &BlockRenderer,
    regions: &impl RegionSource,
    delta: f32,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
    lod: &Lod,
) {
    for request in draw.lights.drain(..) {
        lights.enqueue(lighting, &request);
    }
    if !lighting.enabled() {
        return;
    }
    for reference in blocks.light_view() {
        let tile = world.resolve_tile(reference);
        if let Some(building) = tile.build.clone() {
            mindustry::graphics::building_lights::draw_building_light(
                world, units, &building, delta, regions, draw, lights, lighting, lod,
            );
        } else {
            let block = world.resolve_block(&tile.block);
            if block.emit_light {
                lights.add(lighting, tile.worldx(), tile.worldy(), block.light_radius,
                    block.light_color, block.light_color.a);
            }
        }
        let tile = world.resolve_tile(reference);
        if !world.resolve_block(&tile.block).obstructs_light {
            let floor = world.resolve_block(&tile.floor);
            let overlay = world.resolve_block(&tile.overlay);
            if !floor.obstructs_light && overlay.emit_light {
                lights.add(lighting, tile.worldx(), tile.worldy(), overlay.light_radius,
                    overlay.light_color, overlay.light_color.a);
            }
            if world.floor(&tile.floor).unwrap().force_draw_light
                || (!overlay.obstructs_light && floor.emit_light)
            {
                lights.add(lighting, tile.worldx(), tile.worldy(), floor.light_radius,
                    floor.light_color, floor.light_color.a);
            }
        }
    }
}
