// Source: core/src/mindustry/world/Block.java (drawPlace, drawPlaceText, percentSolid)
// Source: core/src/mindustry/world/blocks/production/{Drill,BurstDrill,BeamDrill,WallCrafter}.java
// Source: core/src/mindustry/world/blocks/production/{GenericCrafter,AttributeCrafter,Pump,SolidPump}.java
use super::{
    BeamDrill, Drill, GenericCrafter, OreSample, ProductionBlock, ProductionRuntime,
    beam_drill::wall_drop,
    render::drill_item_region,
    runtime::{ProductionState, attribute_sum, linked_tiles_as},
};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, geom::Geometry},
        util::strings,
    },
    core::World,
    entities::UnitWorld,
    graphics::{
        DrawList, Drawf, Pal,
        draw::{FontKind, RegionSource, TextureRegion, align},
    },
    ui::Bundle,
    world::{Block, Building, TILE_SIZE, draw::sprite},
};

/// Cursor preview in world coordinates. The host measures the same outline
/// font used by the renderer at FontData scale 1 / 4 / Scl.
pub struct ProductionPlacement<'a> {
    pub world: &'a World,
    pub block: &'a Block,
    pub x: i32,
    pub y: i32,
    pub rotation: i32,
    pub valid: bool,
    pub bundle: &'a Bundle,
    pub pixelate: bool,
    pub measure: &'a dyn Fn(&str) -> [f32; 2],
}

impl ProductionPlacement<'_> {
    fn center(&self) -> (f32, f32) {
        (
            self.x as f32 * TILE_SIZE + self.block.offset,
            self.y as f32 * TILE_SIZE + self.block.offset,
        )
    }

    fn text(&self, draw: &mut DrawList, text: &str, valid: bool) -> f32 {
        if self.pixelate {
            return 0.0;
        }
        let color = if valid { Pal::ACCENT } else { Pal::REMOVE };
        let [width, height] = (self.measure)(text);
        let (x, y) = self.center();
        let y = y + self.block.size as f32 * TILE_SIZE / 2.0 + 3.0;
        let integer = draw.text_integer_positions;
        draw.text_integer_positions = false;
        draw.color = color;
        draw.text(
            text,
            [x, y + height + 1.0],
            0.25,
            0.0,
            align::CENTER | align::TOP,
            FontKind::Outline,
        );
        draw.text_integer_positions = integer;
        let from = [x - width / 2.0 - 2.0, y - 1.0];
        let to = [x + width / 2.0 + 1.5, y - 1.0];
        draw.stroke = 2.0;
        draw.color = Color::DARK_GRAY;
        draw.line(from, to);
        draw.stroke = 1.0;
        draw.color = color;
        draw.line(from, to);
        draw.reset();
        width
    }

    fn speed(&self, draw: &mut DrawList, key: &str, rate: f32, decimals: i32) -> f32 {
        self.text(
            draw,
            &self.bundle.format(key, &[&strings::fixed(rate, decimals)]),
            self.valid,
        )
    }

    fn icon(&self, draw: &mut DrawList, width: f32, icon: &TextureRegion, ratio: f32) {
        let (x, y) = self.center();
        let x = x - width / 2.0 - 4.0;
        let y = y + self.block.size as f32 * TILE_SIZE / 2.0 + 5.0;
        let size = 24.0 / 4.0;
        draw.mix = Color::DARK_GRAY;
        draw.sprite(&icon.name, x, y - 1.0, size * ratio, size, 0.0);
        draw.reset();
        draw.sprite(&icon.name, x, y, size * ratio, size, 0.0);
    }

    fn drill(
        &self,
        drill: &Drill,
        time: impl FnOnce(OreSample) -> f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let Some(center) = self.world.tile(self.x, self.y) else {
            return;
        };
        let tiles = linked_tiles_as(self.world, center, self.block);
        let mut samples = tiles
            .iter()
            .filter_map(|tile| OreSample::from_tile(self.world, tile));
        if let Some((ore, count)) = drill.count_ore(samples.clone()) {
            let width = self.speed(draw, "bar.drillspeed", 60.0 / time(ore) * count as f32, 2);
            let item = &self.world.items[ore.item as usize];
            self.icon(draw, width, item.full_icon.as_ref().unwrap(), 1.0);
            if drill.draw_mine_item {
                let (x, y) = self.center();
                draw.color = item.color;
                sprite(draw, &drill_item_region(self.block, regions), x, y, 0.0);
                draw.color = Color::WHITE;
            }
        } else if samples.any(|ore| !drill.can_mine_drop(ore)) {
            self.text(
                draw,
                self.bundle.get("bar.drilltierreq").unwrap(),
                self.valid,
            );
        }
    }

    fn beam(&self, drill: &BeamDrill, draw: &mut DrawList) {
        let mut last = None;
        let mut multiple = false;
        let mut invalid = false;
        let mut count = 0;
        let dir = Geometry::d4(self.rotation);
        for index in 0..self.block.size {
            let start = drill.nearby_side(self.block, self.x, self.y, self.rotation, index);
            let mut length = drill.range - 1;
            let mut color = Pal::REMOVE;
            if let Some((distance, tile)) = drill.first_solid(self.world, start, self.rotation) {
                length = distance;
                if let Some(item) = wall_drop(self.world, tile) {
                    if drill.can_mine_drop(self.world, item) {
                        multiple |= last.is_some_and(|previous| previous != item);
                        last = Some(item);
                        count += 1;
                        color = Pal::PLACING;
                    } else {
                        invalid = true;
                    }
                }
            }
            Drawf::dash_line_auto(
                draw,
                color,
                start.0 as f32 * TILE_SIZE,
                start.1 as f32 * TILE_SIZE,
                (start.0 + dir.x * length) as f32 * TILE_SIZE,
                (start.1 + dir.y * length) as f32 * TILE_SIZE,
            );
        }
        // Unlike BeamDrillBuild.lastItem, drawPlace keeps the final item
        // for its rate even when the beams face several different ores.
        if let Some(item) = last {
            let rate = 60.0 / drill.get_drill_time(Some(item)) * count as f32;
            let width = self.speed(draw, "bar.drillspeed", rate, 2);
            if !multiple {
                let icon = self.world.items[item as usize].full_icon.as_ref().unwrap();
                self.icon(draw, width, icon, 1.0);
            }
        } else if invalid {
            self.text(draw, self.bundle.get("bar.drilltierreq").unwrap(), false);
        }
    }

    fn pump(&self, pump: &super::Pump, draw: &mut DrawList) {
        if !self.valid {
            return;
        }
        let Some(center) = self.world.tile(self.x, self.y) else {
            return;
        };
        let mut drop = None;
        let mut amount = 0.0;
        for tile in linked_tiles_as(self.world, center, self.block) {
            let floor = self.world.floor(&tile.floor).unwrap();
            if let Some(liquid) = floor.liquid_drop {
                if drop.is_some_and(|last| last != liquid) {
                    return;
                }
                drop = Some(liquid);
                amount += floor.liquid_multiplier;
            }
        }
        if let Some(liquid) = drop {
            let width = self.speed(draw, "bar.pumpspeed", amount * pump.pump_amount * 60.0, 0);
            let icon = self.world.liquids[liquid as usize]
                .full_icon
                .as_ref()
                .unwrap();
            self.icon(draw, width, icon, icon.width / icon.height);
        }
    }

    fn solid_pump(&self, pump: &super::SolidPump, draw: &mut DrawList) {
        let Some(attribute) = pump.attribute else {
            return;
        };
        let size = self.block.size as f32;
        let sum = attribute_sum(self.world, self.x, self.y, self.block, Some(attribute));
        let solid = self.world.tile(self.x, self.y).map_or(0.0, |center| {
            linked_tiles_as(self.world, center, self.block)
                .into_iter()
                .filter(|tile| !self.world.floor(&tile.floor).unwrap().is_liquid)
                .count() as f32
                / size
                / size
        });
        let efficiency = Mathf::max(sum / size / size + solid * pump.base_efficiency, 0.0);
        let percent = (efficiency * 100.0).round() as i32;
        self.text(
            draw,
            &self
                .bundle
                .format("bar.efficiency", &[&percent.to_string()]),
            self.valid,
        );
    }

    fn attribute_crafter(&self, config: &super::AttributeCrafter, draw: &mut DrawList) {
        let efficiency = config.display_efficiency && config.boost_scale > 0.0;
        let scaled = config.display_scaled_output && config.output_scale > 0.0;
        if !efficiency && !scaled {
            return;
        }
        let sum = attribute_sum(
            self.world,
            self.x,
            self.y,
            self.block,
            Some(config.attribute),
        );
        let mut text = String::new();
        if efficiency {
            let percent = ((config.base_efficiency
                + Mathf::min(config.max_boost, config.boost_scale * sum))
                * 100.0) as i32;
            text.push_str(
                &self
                    .bundle
                    .format("bar.efficiency", &[&percent.to_string()]),
            );
        }
        if scaled {
            // Placement uses 1, not the live outputMultiplier's baseEfficiency.
            let percent =
                ((1.0 + Mathf::min(config.max_boost, config.output_scale * sum)) * 100.0) as i32;
            text.push('\n');
            text.push_str(&self.bundle.format("bar.yield", &[&percent.to_string()]));
        }
        self.text(draw, &text, self.valid);
    }

    pub fn draw_place(
        &self,
        definition: &ProductionBlock,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        potential_links: impl FnOnce(&mut DrawList),
    ) {
        // These two overrides don't invoke Block.drawPlace.
        match definition {
            ProductionBlock::BeamDrill(drill) => return self.beam(drill, draw),
            ProductionBlock::WallCrafter(config) => {
                let scan = config.scan(self.block, self.world, self.x, self.y, self.rotation);
                self.speed(
                    draw,
                    "bar.drillspeed",
                    60.0 / config.drill_time * scan.efficiency,
                    2,
                );
                return;
            }
            _ => {}
        }
        potential_links(draw);
        if let Some(crafter) = definition.crafter() {
            crafter.draw_overlay(self.world, self.block, self.center(), self.rotation, draw);
        }
        match definition {
            ProductionBlock::Drill(drill) => self.drill(
                drill,
                |ore| drill.get_drill_time(ore.item, ore.hardness),
                regions,
                draw,
            ),
            ProductionBlock::BurstDrill(burst) => self.drill(
                &burst.drill,
                |ore| burst.get_drill_time(ore.item),
                regions,
                draw,
            ),
            ProductionBlock::Pump(pump) => self.pump(pump, draw),
            ProductionBlock::SolidPump(pump) => self.solid_pump(pump, draw),
            ProductionBlock::Fracker(fracker) => self.solid_pump(&fracker.pump, draw),
            ProductionBlock::AttributeCrafter(config) => self.attribute_crafter(config, draw),
            _ => {}
        }
    }
}

impl GenericCrafter {
    pub fn draw_overlay(
        &self,
        world: &World,
        block: &Block,
        (x, y): (f32, f32),
        rotation: i32,
        draw: &mut DrawList,
    ) {
        let Some(liquids) = &self.output_liquids else {
            return;
        };
        let distance = block.size as f32 * TILE_SIZE / 2.0 + 4.0;
        for (stack, &direction) in liquids.iter().zip(&self.liquid_output_directions) {
            if direction != -1 {
                let dir = Geometry::d4(direction + rotation);
                let icon = world.liquids[stack.liquid as usize]
                    .full_icon
                    .as_ref()
                    .unwrap();
                draw.sprite(
                    &icon.name,
                    x + dir.x as f32 * distance,
                    y + dir.y as f32 * distance,
                    8.0,
                    8.0,
                    0.0,
                );
            }
        }
    }
}

impl ProductionRuntime {
    pub fn draw_select(
        &self,
        world: &World,
        units: &UnitWorld,
        building: &Building,
        draw: &mut DrawList,
    ) -> bool {
        let Some(handle) = self.blocks.get(&building.block.object_id()) else {
            return false;
        };
        let block = world.resolve_block(&building.block);
        let definition = handle.borrow();
        if let Some(crafter) = definition.crafter() {
            crafter.draw_overlay(
                world,
                block,
                (building.x, building.y),
                building.rotation,
                draw,
            );
            return true;
        }
        if !matches!(
            &*definition,
            ProductionBlock::Drill(_)
                | ProductionBlock::BurstDrill(_)
                | ProductionBlock::BeamDrill(_)
        ) {
            return false;
        }
        let state = if let Some(payload) = world
            .building_ref_parts(units)
            .find_payload(&building.reference)
        {
            &payload.production.as_ref().unwrap().state
        } else {
            &self.states[&building.id]
        };
        let item = match state {
            ProductionState::Drill { dominant_item, .. }
            | ProductionState::BurstDrill { dominant_item, .. } => *dominant_item,
            ProductionState::BeamDrill(beam) => beam.facing.last_item,
            _ => unreachable!(),
        };
        building.draw_item_selection(
            block,
            item.map(|id| &world.items[id as usize].unlockable),
            draw,
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        graphics::draw::Primitive,
        type_::Item,
        world::{BlockClass, BlockStore},
    };

    #[test]
    fn mixed_beam_preview_uses_final_ore_rate_without_icon_and_shows_blocked_tier() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let walls = [0, 1].map(|item| {
            let mut wall = Block::new(item + 1, format!("wall-{item}"));
            wall.solid = true;
            wall.item_drop = Some(item);
            blocks.declare(wall, BlockClass::StaticWall)
        });
        let mut world = World::new(blocks, 2, 0);
        world.items = vec![
            Item::new(0, "copper", Color::WHITE),
            Item::new(1, "lead", Color::WHITE),
        ];
        world.resize(5, 2).getn_mut(3, 0).block = walls[0].clone();
        world.tiles.getn_mut(4, 1).block = walls[1].clone();
        let mut block = Block::new(3, "beam");
        block.size = 2;
        block.offset = 4.0;
        let mut beam = BeamDrill::new(&mut block);
        beam.drill_multipliers.insert(1, 2.0);
        let scan = beam.scan(&block, &world, 0, 0, 0);
        assert_eq!((scan.facing_amount, scan.last_item), (2, None));
        let mut bundle = Bundle::default();
        bundle.put("bar.drillspeed", "speed {0}");
        bundle.put("bar.drilltierreq", "tier");
        let preview = ProductionPlacement {
            world: &world,
            block: &block,
            x: 0,
            y: 0,
            rotation: 0,
            valid: true,
            bundle: &bundle,
            pixelate: false,
            measure: &|_| [20.0, 5.0],
        };
        let mut draw = DrawList::new();
        preview.beam(&beam, &mut draw);
        assert!(
            draw.commands
                .iter()
                .any(|command| matches!(&command.primitive,
                    Primitive::Text { text, position: [4.0, 21.0], integer_positions: false, .. }
                    if text == "speed 1.20" && command.color == Pal::ACCENT
                ))
        );
        assert!(
            !draw
                .commands
                .iter()
                .any(|command| matches!(command.primitive, Primitive::Sprite { .. }))
        );

        beam.blocked_items = Some(vec![0, 1]);
        draw.commands.clear();
        preview.beam(&beam, &mut draw);
        assert!(
            draw.commands
                .iter()
                .any(|command| matches!(&command.primitive,
                    Primitive::Text { text, .. } if text == "tier" && command.color == Pal::REMOVE
                ))
        );
    }
}
