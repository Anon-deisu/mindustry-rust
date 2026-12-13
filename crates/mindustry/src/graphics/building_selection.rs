// Source: core/src/mindustry/graphics/OverlayRenderer.java (selected block)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawSelect)
// Source: core/src/mindustry/world/blocks/sandbox/ItemSource.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidSource.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java (drawSelect)
// Source: core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java (LogicBuild.drawConfigure)
use crate::{
    core::World,
    entities::UnitWorld,
    game::Rules,
    graphics::{DrawList, Drawf, FontKind, Pal},
    world::{
        BuildingRef,
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            logic::{building_state, runtime::{LogicDefinition, LogicState}},
            payloads::{PayloadContent, PayloadState},
            production::runtime::ProductionState,
            units::cargo_runtime::{CargoDefinition, CargoState},
        },
    },
};

fn item_selection(
    world: &World, building: &crate::world::Building, item: Option<&crate::ctype::ContentRef>,
    draw: &mut DrawList,
) {
    let Some(item) = item else { return; };
    let region = world.items.resolve(item).full_icon.as_ref().unwrap();
    selection_icon(world, building, region, draw);
}

/// BuildingComp.drawItemSelection uses fullIcon's aspect ratio at iconSmall / 4.
fn selection_icon(
    world: &World, building: &crate::world::Building, region: &crate::graphics::draw::TextureRegion,
    draw: &mut DrawList,
) {
    let half = world.resolve_block(&building.block).size as f32 * crate::world::TILE_SIZE / 2.0;
    let (x, y) = (building.x - half, building.y + half);
    let height = 24.0 / 4.0;
    let width = height * region.width / region.height;
    draw.mix = crate::arc::graphics::Color::DARK_GRAY;
    draw.sprite(&region.name, x, y - 1.0, width, height, 0.0);
    draw.reset();
    draw.sprite(&region.name, x, y, width, height, 0.0);
}
pub fn draw_item_select(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    draw: &mut DrawList,
) -> bool {
    let building = world.resolve_building_ref(units, reference, None);
    let block = world.resolve_block(&building.block);
    let object_id = building.block.object_id();
    if let Some(definition) = world.defense.blocks.get(&object_id) {
        let config = definition.borrow();
        if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(config) = &*config {
            crate::graphics::Drawf::dash_circle(
                draw, building.x, building.y, config.base.range,
                crate::game::Team::get(building.team as i32).color,
            );
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::RepairTurret(config) = &*config
        {
            config.draw_select(building, draw);
            return true;
        }
    }
    if let Some(PayloadState::Router(state)) = world.payloads.states.get(&building.id) {
        if let Some(sorted) = &state.sorted {
            let icon = match sorted {
                PayloadContent::Block(block) => world.resolve_block(block).full_icon.as_ref(),
                PayloadContent::Unit(unit) => units.resolve_unit_type(unit).full_icon.as_ref(),
                PayloadContent::Other(_) => unreachable!("PayloadRouter selects blocks and units"),
            };
            selection_icon(world, building, icon.unwrap(), draw);
        }
        return true;
    }
    if let Some(state) = world.production.states.get(&building.id) {
        let item = match state {
            ProductionState::Drill { dominant_item, .. }
            | ProductionState::BurstDrill { dominant_item, .. } => dominant_item,
            ProductionState::BeamDrill(state) => &state.facing.last_item,
            _ => return false,
        };
        item_selection(world, building, item.as_ref(), draw);
        return true;
    }
    if let Some(definition) = world.logistics.definitions.get(&object_id) {
        let config = definition.borrow();
        if let Some(config) = config.power_node() {
            config.draw_select(building, draw);
            return true;
        }
        if matches!(
            &*config,
            LogisticsBlock::ItemSource(_) | LogisticsBlock::LiquidSource(_)
            | LogisticsBlock::Unloader(_) | LogisticsBlock::DirectionalUnloader(_)
            | LogisticsBlock::Sorter(_) | LogisticsBlock::DuctRouter(_) | LogisticsBlock::StackRouter(_)
        ) {
            let state = world
                .logistics
                .states
                .get_ref(reference)
                .or_else(|| {
                    world
                        .building_ref_parts(units)
                        .find_payload(reference)
                        .and_then(|payload| payload.logistics.as_deref())
                })
                .unwrap();
            match state {
                LogisticsState::ItemSource(state) => {
                    state.draw_item_selection(block, building, &world.items, draw);
                }
                LogisticsState::LiquidSource(state) => {
                    state.draw_item_selection(world, building, draw);
                }
                LogisticsState::Unloader(state) => item_selection(world, building, state.sort_item.as_ref(), draw),
                LogisticsState::DirectionalUnloader(state) => item_selection(world, building, state.unload_item.as_ref(), draw),
                LogisticsState::Sorter(state) => item_selection(world, building, state.sort_item.as_ref(), draw),
                LogisticsState::DuctRouter(state) => item_selection(world, building, state.sort_item.as_ref(), draw),
                LogisticsState::StackRouter(state) => item_selection(world, building, state.router.sort_item.as_ref(), draw),
                _ => unreachable!(),
            }
            return true;
        }
    }
    if let Some(definition) = world.cargo.definitions.get(&object_id) {
        let config = definition.borrow();
        if let CargoDefinition::UnloadPoint(config) = &*config {
            let state = world.cargo.state_ref(reference);
            let state = state.borrow();
            let CargoState::UnloadPoint(state) = &*state else {
                unreachable!("Cargo unload point retains its original subclass state");
            };
            state.draw_item_selection(config, block, building, &world.items, draw);
            return true;
        }
    }
    false
}

fn draw_configure_base(world: &World, building: &crate::world::Building, draw: &mut DrawList) {
    let radius = world.resolve_block(&building.block).size as f32 * crate::world::TILE_SIZE / 2.0 + 1.0;
    draw.color = Pal::ACCENT;
    draw.stroke = 1.0;
    super::drawf::axis_square(draw, building.x, building.y, radius);
    draw.reset();
}

/// OverlayRenderer.drawTop uses the configured building, not the hovered tile.
pub fn draw_configure(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    rules: &Rules,
    pixelate: bool,
    ui_scale: f32,
    draw: &mut DrawList,
    mut measure: impl FnMut(FontKind, &str, f32) -> [f32; 2],
) -> bool {
    let building = world.resolve_building_ref(units, reference, None);
    let logic = world.processors.definitions.get(&building.block.object_id()).map(|def| def.borrow());
    if let Some(LogicDefinition::Processor(definition)) = logic.as_deref() {
        let LogicState::Processor(processor) =
            building_state::logic_state(&world.processors, world, units, reference).unwrap()
        else {
            unreachable!()
        };
        draw_configure_base(world, building, draw);
        if !world.resolve_block(&building.block).privileged {
            Drawf::circles(draw, building.x, building.y, definition.range, Pal::ACCENT);
        }

        // A transformed link can point at any tile of a multiblock.
        let targets = processor.links.iter().filter_map(|link| {
            let target = world.build(link.x, link.y)?;
            definition.valid_link(building, world, Some(target), rules).then_some((link, target))
        });
        for (_, target) in targets.clone() {
            let radius = world.resolve_block(&target.block).size as f32 * crate::world::TILE_SIZE / 2.0 + 1.0;
            Drawf::square(draw, target.x, target.y, radius, 45.0, Pal::PLACE, Pal::GRAY, 1.0);
        }
        // Draw all names after the outlines, as in LogicBuild.drawConfigure.
        for (link, target) in targets {
            super::building_select_base::draw_place_text(
                world.resolve_block(&target.block), target.tile_x(), target.tile_y(), &link.name,
                true, pixelate, ui_scale, draw, &mut measure,
            );
        }
        return true;
    }
    if let Some(definition) = world.logistics.definitions.get(&building.block.object_id()) {
        let config = definition.borrow();
        if let Some(config) = config.power_node() {
            config.draw_configure(world, building, draw);
            return true;
        }
        if crate::world::blocks::distribution::runtime::LogisticsRuntime::draw_bridge_configure(
            world, units, building, draw,
        ) {
            return true;
        }
        if matches!(&*config, LogisticsBlock::LiquidSource(_)) {
            // LiquidSourceBuild inherits BuildingComp.drawConfigure (Lines.square).
            draw_configure_base(world, building, draw);
            return true;
        }
    }
    false
}
