// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/distribution/DirectionBridge.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java
use super::{
    DirectionBridge, ItemBridge, ItemBridgeBuild,
    direction_bridge::bridge_line,
    payload_render::PayloadDrawPhase,
    render::sprite,
    runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState},
    transfer_refs::TransferView,
};
use crate::world::draw::sprite as draw_texture;
use crate::{
    TilePosition,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    core::World,
    entities::{UnitCombatAccess, UnitWorld},
    graphics::{DrawList, Drawf, Layer, Lod, Pal, draw::RegionSource, drawf::line_poly},
    world::{Block, Building, TILE_SIZE, blocks::autotiler::direction},
};

impl ItemBridge {
    /// Lines.line(bridgeRegion, ..., false) with the same end insets in plans and in play.
    pub(super) fn draw_span(
        &self,
        block: &Block,
        [x1, y1]: [f32; 2],
        [x2, y2]: [f32; 2],
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        draw.stroke = self.bridge_width;
        let mut offset = Vec2::new(x2 - x1, y2 - y1);
        offset.set_length(TILE_SIZE / 2.0);
        let (x, y) = (x1 + offset.x, y1 + offset.y);
        let (x2, y2) = (x2 - offset.x, y2 - offset.y);
        let half_stroke = draw.stroke / 2.0;
        let length = Mathf::sqrt((x2 - x) * (x2 - x) + (y2 - y) * (y2 - y));
        let dx = (x2 - x) / length * half_stroke;
        let dy = (y2 - y) / length * half_stroke;
        // DrawList UVs start at the bottom-left; Arc Fill.quad starts at the top-left.
        draw.textured_quad(
            regions.region(&format!("{}-bridge", block.name)).name,
            [
                [x + dy, y - dx],
                [x2 + dy, y2 - dx],
                [x2 - dy, y2 + dx],
                [x - dy, y + dx],
            ],
            [draw.color; 4],
        );
    }

    pub fn draw_place(
        &self,
        world: &World,
        access: &UnitCombatAccess<'_>,
        block: &Block,
        x: i32,
        y: i32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let link = self.find_link(world, access, &block.reference(), x, y, None);
        for dir in 0..4 {
            bridge_line(
                draw,
                Pal::PLACING,
                x as f32 * TILE_SIZE,
                y as f32 * TILE_SIZE,
                direction(dir),
                self.range,
            );
        }
        draw.reset();
        draw.color = Pal::PLACING;
        draw.stroke = 1.0;
        if let Some(link) = link {
            let tile = world.resolve_tile(&link);
            let (lx, ly) = (tile.x as i32, tile.y as i32);
            if (lx - x).abs() + (ly - y).abs() > 1 {
                let rotation =
                    tile.absolute_relative_to(x, y, world.resolve_block(&tile.block).size) as i32;
                let width = if lx == x {
                    TILE_SIZE
                } else {
                    (lx - x).abs() as f32 * TILE_SIZE - TILE_SIZE
                };
                let height = if ly == y {
                    TILE_SIZE
                } else {
                    (ly - y).abs() as f32 * TILE_SIZE - TILE_SIZE
                };
                let left = (x + lx) as f32 / 2.0 * TILE_SIZE - width / 2.0;
                let bottom = (y + ly) as f32 / 2.0 * TILE_SIZE - height / 2.0;
                draw.rect(left, bottom, width, draw.stroke);
                draw.rect(left, bottom + height, width, -draw.stroke);
                draw.rect(left + width, bottom, -draw.stroke, height);
                draw.rect(left, bottom, draw.stroke, height);
                let [dx, dy] = direction(rotation);
                sprite(
                    regions,
                    draw,
                    "bridge-arrow",
                    tile.worldx() + dx as f32 * TILE_SIZE,
                    tile.worldy() + dy as f32 * TILE_SIZE,
                    rotation as f32 * 90.0,
                );
            }
        }
        draw.reset();
    }
}

impl ItemBridgeBuild {
    pub fn draw_select(
        &self,
        config: &ItemBridge,
        world: &World,
        units: &UnitWorld,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let view = TransferView::new(world, units, None, Some(building));
        let source = view.capture(&building.reference);
        if config.link_valid_view(&view, source, self.link, true) {
            self.draw_input(config, &view, building, self.link, regions, draw);
        }
        for &incoming in &self.incoming {
            self.draw_input(config, &view, building, incoming, regions, draw);
        }
        draw.reset();
    }

    fn draw_input(
        &self,
        config: &ItemBridge,
        view: &TransferView<'_>,
        building: &Building,
        position: TilePosition,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if !config.link_valid_view(view, view.capture(&building.reference), position, false) {
            return;
        }
        let world = view.world;
        let tile = world.resolve_tile(building.tile_ref());
        let other = world.tile_at(position).unwrap();
        let block = world.resolve_block(&tile.block);
        let other_block = world.resolve_block(&other.block);
        let linked = position == self.link;
        let (tx, ty) = (tile.drawx(block), tile.drawy(block));
        let (ox, oy) = (other.drawx(other_block), other.drawy(other_block));
        let mut offset = Vec2::ZERO;
        offset.trns(Angles::angle_between(tx, ty, ox, oy), 2.0);
        let phase = if linked { 100.0 } else { 0.0 };
        let alpha = (phase - (world.time * 2.0) % 100.0).abs() / 100.0;
        let rotation = if linked {
            tile.absolute_relative_to(other.x as i32, other.y as i32, block.size)
        } else {
            other.absolute_relative_to(tile.x as i32, tile.y as i32, other_block.size)
        };
        let from = [tx + offset.x, ty + offset.y];
        let to = [ox - offset.x, oy - offset.y];
        draw.color = Pal::GRAY;
        draw.stroke = 2.5;
        line_poly(draw, ox, oy, 4, 2.0, 0.0);
        draw.line(from, to);

        let color = if linked { Pal::PLACE } else { Pal::ACCENT };
        draw.color = color;
        draw.stroke = 1.0;
        draw.line(from, to);
        line_poly(draw, ox, oy, 4, 2.0, 0.0);
        draw.mix = color;
        draw.color = Color::WHITE;
        sprite(
            regions,
            draw,
            &format!("{}-arrow", world.resolve_block(&building.block).name),
            Mathf::lerp(ox, tx, alpha),
            Mathf::lerp(oy, ty, alpha),
            rotation as f32 * 90.0,
        );
        draw.mix = Color::CLEAR;
    }

    pub fn draw_configure(
        &self,
        config: &ItemBridge,
        world: &World,
        units: &UnitWorld,
        building: &Building,
        draw: &mut DrawList,
    ) {
        let tile = world.resolve_tile(building.tile_ref());
        let view = TransferView::new(world, units, None, Some(building));
        let size = world.resolve_block(&tile.block).size;
        Drawf::select(
            draw,
            building.x,
            building.y,
            size as f32 * TILE_SIZE / 2.0 + 2.0,
            Pal::ACCENT,
        );
        for distance in 1..=config.range {
            for dir in 0..4 {
                let [dx, dy] = direction(dir);
                let Some(other) = world.tile(
                    tile.x as i32 + dx * distance,
                    tile.y as i32 + dy * distance,
                ) else {
                    continue;
                };
                if config.link_valid_tiles(&view, &building.block, tile, other, true) {
                    let block = world.resolve_block(&other.block);
                    let linked = other.pos() == self.link;
                    let pulse = if linked {
                        0.0
                    } else {
                        Mathf::absin(world.time, 4.0, 1.0)
                    };
                    Drawf::select(
                        draw,
                        other.drawx(block),
                        other.drawy(block),
                        block.size as f32 * TILE_SIZE / 2.0 + 2.0 + pulse,
                        if linked {
                            Pal::PLACE
                        } else {
                            Pal::BREAK_INVALID
                        },
                    );
                }
            }
        }
    }
}

impl LogisticsRuntime {
    pub fn draw_item_bridge(
        world: &World,
        build: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
        bridge_opacity: f32,
    ) -> bool {
        let Some(config) = world.logistics.definition(&build.block) else {
            return false;
        };
        draw.z = Layer::BLOCK;
        Self::draw_bridge_state(
            world,
            build,
            &config,
            world.logistics.states.get_ref(&build.object_ref()).unwrap(),
            regions,
            draw,
            lod,
            bridge_opacity,
            PayloadDrawPhase::Complete,
        )
    }
    pub(crate) fn draw_bridge_state(
        world: &World,
        build: &Building,
        definition: &LogisticsBlock,
        state: &LogisticsState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
        bridge_opacity: f32,
        phase: PayloadDrawPhase,
    ) -> bool {
        if let Some(config) = definition.direction_bridge() {
            let liquid = match definition {
                LogisticsBlock::DirectionLiquidBridge(config) => Some(config),
                _ => None,
            };
            return draw_direction_bridge(
                world,
                build,
                config,
                liquid,
                regions,
                draw,
                lod,
                bridge_opacity,
                phase,
            );
        }
        let Some(config) = definition.item_bridge() else {
            return false;
        };
        let state = state.item_bridge().unwrap();
        let block = world.resolve_block(&build.block);
        draw.z = Layer::BLOCK;
        crate::graphics::BlockRenderer::draw_building_default(build, block, regions, draw);
        draw.z = Layer::POWER;
        let (Some(tile), Some(other)) = (build.tile_ref_opt(), world.tile_at(state.link)) else {
            return true;
        };
        let tile = world.resolve_tile(tile);
        if !config.link_valid_tiles(world, &build.block, tile, other, true)
            || bridge_opacity.abs() <= 0.000001
        {
            return true;
        }
        let other_block = world.resolve_block(&other.block);
        let direction = tile.absolute_relative_to(
            other.x as i32,
            other.y as i32,
            world.resolve_block(&tile.block).size,
        ) as i32;
        if config.pulse {
            draw.color = Color::WHITE;
            draw.color
                .lerp(Color::BLACK, Mathf::absin(world.time, 6.0, 0.07));
        }
        let warmup = if block.has_power { state.warmup } else { 1.0 };
        draw.color.a = if config.fade_in {
            Mathf::max(warmup, 0.25)
        } else {
            1.0
        } * bridge_opacity;
        sprite(
            regions,
            draw,
            &format!("{}-end", block.name),
            build.x,
            build.y,
            direction as f32 * 90.0 + 90.0,
        );
        sprite(
            regions,
            draw,
            &format!("{}-end", block.name),
            other.drawx(other_block),
            other.drawy(other_block),
            direction as f32 * 90.0 + 270.0,
        );
        config.draw_span(
            block,
            [build.x, build.y],
            [other.worldx(), other.worldy()],
            regions,
            draw,
        );
        let distance = (other.x as i32 - tile.x as i32)
            .abs()
            .max((other.y as i32 - tile.y as i32).abs())
            - 1;
        draw.color = Color::WHITE;
        if lod.l1 {
            let arrows = (distance as f32 * TILE_SIZE / config.arrow_spacing) as i32;
            let [dx, dy] = crate::world::blocks::autotiler::direction(direction);
            for arrow in 0..arrows {
                draw.color.a = Mathf::absin(
                    arrow as f32 - state.time / config.arrow_time_scale,
                    config.arrow_period,
                    1.0,
                ) * warmup
                    * bridge_opacity
                    * lod.alpha1;
                let offset =
                    TILE_SIZE / 2.0 + arrow as f32 * config.arrow_spacing + config.arrow_offset;
                sprite(
                    regions,
                    draw,
                    &format!("{}-arrow", block.name),
                    build.x + dx as f32 * offset,
                    build.y + dy as f32 * offset,
                    direction as f32 * 90.0,
                );
            }
        }
        draw.reset();
        true
    }
}

fn draw_direction_bridge(
    world: &World,
    build: &Building,
    config: &DirectionBridge,
    liquid_config: Option<&super::direction_liquid_bridge::DirectionLiquidBridge>,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    lod: &Lod,
    opacity: f32,
    phase: PayloadDrawPhase,
) -> bool {
    let block = world.resolve_block(&build.block);
    draw.z = Layer::BLOCK;
    if let Some(config) = liquid_config {
        if phase.cached() {
            sprite(
                regions,
                draw,
                &format!("{}-bottom", block.name),
                build.x,
                build.y,
                0.0,
            );
        }
        if !phase.dynamic() {
            return true;
        }
        let fluids = build.liquids.as_ref().unwrap();
        if fluids.current_amount() > 0.001 {
            crate::world::blocks::liquid::render::draw_tiled_frames(
                world,
                build,
                regions,
                draw,
                config.liquid_padding,
                fluids.current(),
                fluids.current_amount() / block.liquid_capacity,
            );
        }
    }
    if liquid_config.is_some() || phase.cached() {
        draw_texture(draw, &block.base_region(regions), build.x, build.y, 0.0);
        sprite(
            regions,
            draw,
            &format!("{}-dir", block.name),
            build.x,
            build.y,
            build.rotation as f32 * 90.0,
        );
    }
    if !phase.dynamic() {
        return true;
    }
    if let Some(link) = config.find_link_building(world, build) {
        let other = world.build_at(link).unwrap();
        draw.z = Layer::POWER - 1.0;
        let liquid_color = liquid_config.map(|_| {
            let fluids = build.liquids.as_ref().unwrap();
            let mut color = world.liquids[fluids.current() as usize].color;
            color.a *= fluids.current_amount() / block.liquid_capacity;
            color
        });
        DirectionBridge::draw_bridge(
            block,
            build.rotation,
            [build.x, build.y],
            [other.x, other.y],
            liquid_color,
            regions,
            draw,
            lod,
            opacity,
        );
    }
    true
}

impl DirectionBridge {
    pub(super) fn draw_bridge(
        block: &Block,
        rotation: i32,
        [x1, y1]: [f32; 2],
        [x2, y2]: [f32; 2],
        liquid_color: Option<Color>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
        opacity: f32,
    ) {
        draw.color.a = opacity;
        let angle = Angles::angle_between(x1, y1, x2, y2);
        let x = (x1 + x2) / 2.0;
        let y = (y1 + y2) / 2.0;
        let len = (x1 - x2).abs().max((y1 - y2).abs()) - block.size as f32 * TILE_SIZE;
        let region = regions.region(&format!("{}-bridge", block.name));
        draw.sprite(&region.name, x, y, len, region.height * region.scale, angle);
        if let Some(color) = liquid_color {
            draw.color = color;
            draw.color.a *= opacity;
            let region = regions.region(&format!("{}-bridge-liquid", block.name));
            draw.sprite(&region.name, x, y, len, region.height * region.scale, angle);
            draw.color = Color::WHITE;
            draw.color.a = opacity;
        }
        let bottom = format!("{}-bridge-bottom", block.name);
        if regions.has_region(&bottom) {
            let region = regions.region(&bottom);
            draw.color = Color::new(0.4, 0.4, 0.4, 0.4 * opacity);
            draw.sprite(&region.name, x, y, len, region.height * region.scale, angle);
            draw.reset();
        }
        draw.color.a = opacity;
        if lod.l1 {
            draw.color.a = lod.alpha1;
            let [dx, dy] = direction(rotation);
            let mut distance = 6.0;
            while distance <= len + block.size as f32 * TILE_SIZE - 5.0 {
                sprite(
                    regions,
                    draw,
                    &format!("{}-arrow", block.name),
                    x1 + dx as f32 * distance,
                    y1 + dy as f32 * distance,
                    angle,
                );
                distance += 5.0;
            }
        }
        draw.reset();
    }
}
