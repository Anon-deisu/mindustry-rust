// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawSelect)
// Source: core/src/mindustry/world/Block.java (drawPlaceText/drawOverlay)
// Source: core/src/mindustry/world/blocks/production/GenericCrafter.java (drawOverlay)
use crate::{
    arc::{graphics::Color, math::geom::Geometry},
    core::World,
    entities::UnitWorld,
    game::GameState,
    graphics::{DrawList, FontKind, Pal, draw::align},
    ui::{Bundle, format::format_time},
    world::{Building, BuildingRef, TILE_SIZE, meta::BlockStatus},
};

/// The existing polymorphic Building.status dispatch shared by status diamonds
/// and BuildingComp's inactive-unit-factory selection text.
pub fn building_status(
    world: &World,
    units: &UnitWorld,
    building: &Building,
    game: &GameState,
) -> BlockStatus {
    use crate::world::blocks::distribution::runtime::{LogisticsState, world_power_logistics};

    // ItemBridgeBuild.shouldConsume uses the link result from updateTile.
    // A disconnected bridge reports noOutput before the efficiency check.
    if let Some(state @ (LogisticsState::ItemBridge(_) | LogisticsState::LiquidBridge(_)
        | LogisticsState::BufferedItemBridge(_))) = world_power_logistics(world, &building.reference)
    {
        return building.status(game.tick, state.should_consume(building), true);
    }
    // BatteryBuild.status follows the charge on this battery, even when
    // its graph changes or the building does not run updateTile.
    if matches!(
        world.logistics.definition(&building.block).as_deref(),
        Some(crate::world::blocks::distribution::runtime::LogisticsBlock::Battery(_))
    ) {
        return crate::world::blocks::power::Battery::status(building);
    }
    if let Some(definition) = world.payloads.definitions.get(&building.block.object_id()) {
        let is_unit = matches!(&*definition.borrow(), crate::world::blocks::payloads::PayloadDefinition::Units(_));
        if let (
            true,
            crate::world::blocks::payloads::PayloadState::Units(state),
        ) = (
            is_unit,
            crate::world::blocks::payloads::update::payload_state(world, units, &building.reference, None),
        ) {
            return crate::world::blocks::units::UnitDefinition::status(state, world, building, units, game);
        }
    }
    crate::ai::types::building_status(world, units, building, game)
}

/// Base BuildingComp.drawSelect. Existing subclass selection rendering follows
/// this call; their base has no overlay except GenericCrafter's liquid outputs.
pub fn draw_select(
    world: &World,
    units: &UnitWorld,
    game: &GameState,
    reference: &BuildingRef,
    bundle: &Bundle,
    pixelate: bool,
    ui_scale: f32,
    draw: &mut DrawList,
    measure: impl FnMut(FontKind, &str, f32) -> [f32; 2],
) {
    let building = world.resolve_building_ref(units, reference, None);
    let block = world.resolve_block(&building.block);
    if let Some(definition) = world.production.blocks.get(&building.block.object_id()) {
        let definition = definition.borrow();
        if let Some(crafter) = definition.crafter() {
            if let Some(outputs) = &crafter.output_liquids {
                for (index, output) in outputs.iter().enumerate() {
                    let direction = if index < crafter.liquid_output_directions.len() {
                        crafter.liquid_output_directions[index]
                    } else {
                        -1
                    };
                    if direction != -1 {
                        let direction = direction.wrapping_add(building.rotation);
                        let distance = block.size as f32 * TILE_SIZE / 2.0 + 4.0;
                        let region = world.liquids.resolve(&output.liquid).full_icon.as_ref().unwrap();
                        draw.sprite(
                            &region.name,
                            building.x + Geometry::d4x(direction) as f32 * distance,
                            building.y + Geometry::d4y(direction) as f32 * distance,
                            8.0, 8.0, 0.0,
                        );
                    }
                }
            }
        }
    }
    if building_status(world, units, building, game) == BlockStatus::InactiveUnitFactory {
        let remaining = (f64::from(game.rules.borrow().unit_activation_delay(building.team)) - game.tick).max(0.0) as f32;
        let text = bundle.format("rules.unitfactoryactivation.objective", &[&format_time(remaining)]);
        let tile = world.resolve_tile(building.tile_ref());
        draw_place_text(block, tile.x as i32, tile.y as i32, &text, false, pixelate, ui_scale, draw, measure);
    }
}

/// Block.drawPlaceText returns the measured world width for the output icon.
pub fn draw_place_text(
    block: &crate::world::Block, x: i32, y: i32, text: &str, valid: bool,
    pixelate: bool, ui_scale: f32, draw: &mut DrawList,
    mut measure: impl FnMut(FontKind, &str, f32) -> [f32; 2],
) -> f32 {
    if pixelate { return 0.0; }
    let scale = 0.25 / ui_scale;
    let [width, height] = measure(FontKind::Outline, text, scale);
    let dx = x as f32 * TILE_SIZE + block.offset;
    let dy = y as f32 * TILE_SIZE + block.offset + block.size as f32 * TILE_SIZE / 2.0 + 3.0;
    let integer_positions = draw.text_integer_positions;
    draw.text_integer_positions = false;
    let color = if valid { Pal::ACCENT } else { Pal::REMOVE };
    draw.color = color;
    // DrawList scale is normalized; native metrics consume the FontData scale on Scl-baked glyphs.
    draw.text(text, [dx, dy + height + 1.0], scale * ui_scale, 0.0,
        align::CENTER | align::TOP, FontKind::Outline);
    draw.stroke = 2.0;
    draw.color = Color::DARK_GRAY;
    draw.line([dx - width / 2.0 - 2.0, dy - 1.0], [dx + width / 2.0 + 1.5, dy - 1.0]);
    draw.stroke = 1.0;
    draw.color = color;
    draw.line([dx - width / 2.0 - 2.0, dy - 1.0], [dx + width / 2.0 + 1.5, dy - 1.0]);
    draw.text_integer_positions = integer_positions;
    draw.reset();
    width
}
