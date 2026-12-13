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
    game::{GameState, Rules},
    graphics::{
        DrawList, Drawf, FontKind, Pal,
        draw::{RegionSource, TextureRegion, align},
    },
    ui::Bundle,
    world::{
        BuildingRef,
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            logic::{
                building_state,
                runtime::{LogicDefinition, LogicState},
            },
            payloads::{PayloadContent, PayloadState},
            production::runtime::ProductionState,
            units::cargo_runtime::{CargoDefinition, CargoState},
        },
    },
};

fn item_selection(
    world: &World,
    building: &crate::world::Building,
    item: Option<&crate::ctype::ContentRef>,
    draw: &mut DrawList,
) {
    let Some(item) = item else {
        return;
    };
    let region = world.items.resolve(item).full_icon.as_ref().unwrap();
    selection_icon(world, building, region, draw);
}

/// BuildingComp.drawItemSelection uses fullIcon's aspect ratio at iconSmall / 4.
fn selection_icon(
    world: &World,
    building: &crate::world::Building,
    region: &crate::graphics::draw::TextureRegion,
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
    combat: &crate::entities::CombatWorld,
    game: &GameState,
    reference: &BuildingRef,
    bundle: &Bundle,
    pixelate: bool,
    ui_scale: f32,
    regions: &dyn RegionSource,
    logic_icon: Option<&TextureRegion>,
    draw: &mut DrawList,
    mut measure: impl FnMut(FontKind, &str, f32) -> [f32; 2],
) -> bool {
    let building = world.resolve_building_ref(units, reference, None);
    let block = world.resolve_block(&building.block);
    let object_id = building.block.object_id();

    if let Some(PayloadState::Units(crate::world::blocks::units::UnitState::Factory(state))) =
        world.payloads.states.get(&building.id)
    {
        let definition = world.payloads.definitions[&object_id].borrow();
        let crate::world::blocks::payloads::PayloadDefinition::Units(
            crate::world::blocks::units::UnitDefinition::Factory(config),
        ) = &*definition
        else {
            unreachable!()
        };
        if config.plans.len() > 1
            && state.current_plan >= 0
            && (state.current_plan as usize) < config.plans.len()
        {
            let unit = units.resolve_unit_type(&config.plans[state.current_plan as usize].unit);
            if let Some(icon) = unit.full_icon.as_ref() {
                selection_icon(world, building, icon, draw);
            }
            return true;
        }
    }
    if let Some(PayloadState::Units(crate::world::blocks::units::UnitState::Assembler(state))) =
        world.payloads.states.get(&building.id)
    {
        let definition = world.payloads.definitions[&object_id].borrow();
        let crate::world::blocks::payloads::PayloadDefinition::Units(
            crate::world::blocks::units::UnitDefinition::Assembler(config),
        ) = &*definition
        else {
            unreachable!()
        };
        for module in &state.modules {
            let module = world.resolve_building_ref(units, module, None);
            let module_block = world.resolve_block(&module.block);
            Drawf::selected(
                draw,
                module.tile_x(),
                module.tile_y(),
                module_block.size,
                module_block.offset,
                Pal::ACCENT,
                &regions.region("block-select"),
            );
        }
        let mut color = Pal::ACCENT;
        color.lerp(Pal::REMOVE, state.invalid_warmup);
        let rect = config.get_rect(block, building.x, building.y, building.rotation);
        Drawf::dash_rect(draw, color, rect.x, rect.y, rect.width, rect.height);
        return true;
    }
    if let Some(PayloadState::Units(crate::world::blocks::units::UnitState::AssemblerModule(
        state,
    ))) = world.payloads.states.get(&building.id)
    {
        if let Some(link) = &state.link {
            let assembler = world.resolve_building_ref(units, link, None);
            let assembler_block = world.resolve_block(&assembler.block);
            Drawf::selected(
                draw,
                assembler.tile_x(),
                assembler.tile_y(),
                assembler_block.size,
                assembler_block.offset,
                Pal::ACCENT,
                &regions.region("block-select"),
            );
        }
        return true;
    }

    if let Some(crate::world::blocks::logic::runtime::LogicState::Processor(processor)) =
        world.processors.states.get(&building.id)
    {
        let definition = world.processors.definitions[&object_id].borrow();
        let crate::world::blocks::logic::runtime::LogicDefinition::Processor(config) = &*definition
        else {
            unreachable!()
        };
        if !crate::world::blocks::logic::LogicBlock::accessible(
            block,
            &game.rules.borrow(),
            game.playtesting_map.is_some(),
        ) {
            return true;
        }
        for unit in units.units.values().filter(|unit| {
            unit.added && !unit.dead
                && matches!(
                    &unit.controller,
                    crate::entities::units::unit_controller::UnitControllerKind::Logic(Some(controller))
                        if controller == reference
                )
        }) {
            Drawf::square(
                draw, unit.x, unit.y, unit.hit_size, unit.rotation + 45.0,
                Pal::ACCENT, Pal::GRAY, 1.0,
            );
        }
        if !pixelate && block.privileged {
            if let Some(tag) = processor.tag.as_deref().filter(|tag| !tag.is_empty()) {
                let scale = 0.25 / ui_scale;
                let [width, _] = measure(FontKind::Outline, tag, scale);
                draw.color = crate::arc::graphics::Color {
                    a: 0.5,
                    ..crate::arc::graphics::Color::WHITE
                };
                draw.text(
                    tag,
                    [
                        building.x - width / 2.0,
                        building.y + crate::world::TILE_SIZE + 1.0,
                    ],
                    0.25,
                    90.0,
                    align::LEFT,
                    FontKind::Outline,
                );
                draw.reset();
            }
        }
        if processor.icon_tag != 0 {
            if let Some(icon) = logic_icon {
                draw.color = crate::arc::graphics::Color {
                    a: 0.5,
                    ..crate::arc::graphics::Color::WHITE
                };
                draw.sprite(
                    &icon.name,
                    building.x,
                    building.y,
                    crate::world::TILE_SIZE,
                    crate::world::TILE_SIZE * icon.height / icon.width,
                    0.0,
                );
                draw.reset();
            }
        }
        let _ = config;
        return true;
    }

    if let Some(PayloadState::Producer(state)) = world.payloads.states.get(&building.id) {
        let definition = world.payloads.definitions[&object_id].borrow();
        if matches!(
            &*definition,
            crate::world::blocks::payloads::PayloadDefinition::Constructor(_)
        ) {
            if let Some(recipe) = &state.recipe {
                let icon = world.resolve_block(recipe).ui_icon.as_ref().unwrap();
                let half = block.size as f32 * crate::world::TILE_SIZE / 2.0;
                draw.mix = crate::arc::graphics::Color::DARK_GRAY;
                draw.sprite(
                    &icon.name,
                    building.x - half - 0.7,
                    building.y + half - 1.0,
                    6.0,
                    6.0,
                    0.0,
                );
                draw.reset();
                draw.sprite(
                    &icon.name,
                    building.x - half,
                    building.y + half,
                    6.0,
                    6.0,
                    0.0,
                );
            }
            return true;
        }
    }

    if let Some(crate::world::blocks::distribution::runtime::LogisticsState::LandingPad(state)) =
        world.logistics.states.get_ref(reference)
    {
        item_selection(world, building, state.config.as_ref(), draw);
        return true;
    }

    if let Some(crate::world::blocks::distribution::runtime::LogisticsState::Accelerator(state)) =
        world.logistics.states.get_ref(reference)
    {
        let definition = world.logistics.definitions[&object_id].borrow();
        let LogisticsBlock::Accelerator(config) = &*definition else {
            unreachable!()
        };
        if state.needs_battery_power(config, world, building) {
            super::building_select_base::draw_place_text(
                block,
                building.tile_x(),
                building.tile_y(),
                bundle.get("bar.nobatterypower").unwrap(),
                false,
                pixelate,
                ui_scale,
                draw,
                &mut measure,
            );
        }
        return true;
    }

    if let Some(crate::world::blocks::distribution::runtime::LogisticsState::Core(_)) =
        world.logistics.states.get_ref(reference)
    {
        draw_core_select(world, units, game, reference, regions, draw);
        return true;
    }
    if let Some(crate::world::blocks::distribution::runtime::LogisticsState::Storage {
        linked_core: Some(core),
    }) = world.logistics.states.get_ref(reference)
    {
        draw_core_select(world, units, game, core, regions, draw);
        return true;
    }

    if let Some(definition) = world.defense.blocks.get(&object_id) {
        let config = definition.borrow();
        if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(config) = &*config
        {
            crate::graphics::Drawf::dash_circle(
                draw,
                building.x,
                building.y,
                config.base.range,
                crate::game::Team::get(building.team as i32).color,
            );
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::RepairTurret(config) = &*config
        {
            config.draw_select(building, draw);
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::RepairTower(config) = &*config
        {
            config.draw_select(building, draw);
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::Mend(config) = &*config {
            let crate::world::blocks::defense::runtime::DefenseState::Mend {
                phase_heat, ..
            } = &world.defense.states[&building.id]
            else {
                unreachable!()
            };
            let range = config.range + phase_heat * config.phase_range_boost;
            let context = crate::ai::block_indexer::BuildingIndexContext::new(world, units);
            let targets = world.block_indexer.each_block(
                world,
                &context,
                Some(building.team),
                building.x,
                building.y,
                range,
                |_| true,
            );
            let mut color = config.base_color;
            color.a = crate::arc::math::Mathf::absin(world.time, 4.0, 1.0);
            let selection = regions.region("block-select");
            for id in targets {
                let target = &world.buildings[&id];
                let definition = world.resolve_block(&target.block);
                Drawf::selected(
                    draw,
                    target.tile_x(),
                    target.tile_y(),
                    definition.size,
                    definition.offset,
                    color,
                    &selection,
                );
            }
            Drawf::dash_circle(draw, building.x, building.y, range, config.base_color);
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::Overdrive(config) = &*config
        {
            let crate::world::blocks::defense::runtime::DefenseState::Overdrive {
                phase_heat, ..
            } = &world.defense.states[&building.id]
            else {
                unreachable!()
            };
            let range = config.range + phase_heat * config.phase_range_boost;
            let context = crate::ai::block_indexer::BuildingIndexContext::new(world, units);
            let targets = world.block_indexer.each_block(
                world,
                &context,
                Some(building.team),
                building.x,
                building.y,
                range,
                |target| world.resolve_block(&target.block).can_overdrive,
            );
            let mut color = config.base_color;
            color.a = crate::arc::math::Mathf::absin(world.time, 4.0, 1.0);
            let selection = regions.region("block-select");
            for id in targets {
                let target = &world.buildings[&id];
                let definition = world.resolve_block(&target.block);
                Drawf::selected(
                    draw,
                    target.tile_x(),
                    target.tile_y(),
                    definition.size,
                    definition.offset,
                    color,
                    &selection,
                );
            }
            Drawf::dash_circle(draw, building.x, building.y, range, config.base_color);
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::Radar(config) = &*config {
            let crate::world::blocks::defense::runtime::DefenseState::Radar(state) =
                &world.defense.states[&building.id]
            else {
                unreachable!()
            };
            state.draw_select(building, block, draw);
            let _ = config;
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::BaseShield(config) =
            &*config
        {
            let crate::world::blocks::defense::runtime::DefenseState::BaseShield(state) =
                &world.defense.states[&building.id]
            else {
                unreachable!()
            };
            state.draw_select(
                building,
                config,
                crate::game::Team::get(building.team as i32).color,
                draw,
            );
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::Regen(config) = &*config {
            let crate::world::blocks::defense::runtime::DefenseState::Regen(state) =
                &world.defense.states[&building.id]
            else {
                unreachable!()
            };
            let targets: Vec<_> = state
                .targets
                .iter()
                .filter_map(|reference| {
                    let target = world.resolve_building_ref(units, reference, None);
                    let definition = world.resolve_block(&target.block);
                    Some((target, definition))
                })
                .collect();
            state.draw_select(
                building,
                config,
                &targets,
                &regions.region("block-select"),
                world.time,
                draw,
            );
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::Shockwave(config) = &*config
        {
            let crate::world::blocks::defense::runtime::DefenseState::Shockwave(state) =
                &world.defense.states[&building.id]
            else {
                unreachable!()
            };
            state.draw_select(building, config, draw);
            return true;
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::TargetDummy(config) = &*config
        {
            let crate::world::blocks::defense::runtime::DefenseState::TargetDummy(state) =
                &world.defense.states[&building.id]
            else {
                unreachable!()
            };
            state.draw_select(
                building,
                crate::game::Team::get(building.team as i32).color,
                draw,
            );
            let _ = config;
            return true;
        }
    }
    if let Some(definition) = world.defense.turrets.blocks.get(&object_id) {
        let definition = definition.borrow();
        if let Some(range) = world.defense.turrets.range(building, &combat.bullet_types) {
            let team_color = crate::game::Team::get(building.team as i32).color;
            Drawf::dash_circle(draw, building.x, building.y, range, team_color);
            if definition.draw_min_range {
                if let Some(state) = world.defense.turrets.states.get(&building.id) {
                    let min_range = state.min_range(&definition, building, &combat.bullet_types);
                    Drawf::dash_circle(draw, building.x, building.y, min_range, team_color);
                }
            }
        }
        return true;
    }
    if let Some(definition) = world.defense.turrets.point_blocks.get(&object_id) {
        let range = definition.borrow().range;
        Drawf::dash_circle(
            draw,
            building.x,
            building.y,
            range,
            crate::game::Team::get(building.team as i32).color,
        );
        return true;
    }
    if let Some(definition) = world.defense.turrets.tractor_blocks.get(&object_id) {
        let range = definition.borrow().range;
        Drawf::dash_circle(
            draw,
            building.x,
            building.y,
            range,
            crate::game::Team::get(building.team as i32).color,
        );
        return true;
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
            LogisticsBlock::ItemSource(_)
                | LogisticsBlock::LiquidSource(_)
                | LogisticsBlock::Unloader(_)
                | LogisticsBlock::DirectionalUnloader(_)
                | LogisticsBlock::Sorter(_)
                | LogisticsBlock::DuctRouter(_)
                | LogisticsBlock::StackRouter(_)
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
                LogisticsState::Unloader(state) => {
                    item_selection(world, building, state.sort_item.as_ref(), draw)
                }
                LogisticsState::DirectionalUnloader(state) => {
                    item_selection(world, building, state.unload_item.as_ref(), draw)
                }
                LogisticsState::Sorter(state) => {
                    item_selection(world, building, state.sort_item.as_ref(), draw)
                }
                LogisticsState::DuctRouter(state) => {
                    item_selection(world, building, state.sort_item.as_ref(), draw)
                }
                LogisticsState::StackRouter(state) => {
                    item_selection(world, building, state.router.sort_item.as_ref(), draw)
                }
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

fn draw_core_select(
    world: &World,
    units: &UnitWorld,
    game: &GameState,
    core_reference: &BuildingRef,
    regions: &dyn RegionSource,
    draw: &mut DrawList,
) {
    let core = world.resolve_building_ref(units, core_reference, None);
    let items = core.items.as_ref().unwrap();
    let shared_storage = core.proximity.iter().any(|reference| {
        world
            .resolve_building_ref(units, reference, None)
            .items
            .as_ref()
            .is_some_and(|storage_items| storage_items.ptr_eq(items))
    });
    let cores = game.teams.cores(core.team);
    if cores.len() <= 1 && !shared_storage {
        return;
    }
    let selection = regions.region("block-select");
    draw.stroke = 1.0;
    for reference in cores {
        let linked_core = world.resolve_building_ref(units, reference, None);
        let block = world.resolve_block(&linked_core.block);
        Drawf::selected(
            draw,
            linked_core.tile_x(),
            linked_core.tile_y(),
            block.size,
            block.offset,
            Pal::ACCENT,
            &selection,
        );
        for storage_reference in &linked_core.proximity {
            let storage = world.resolve_building_ref(units, storage_reference, None);
            if storage
                .items
                .as_ref()
                .is_some_and(|storage_items| storage_items.ptr_eq(items))
            {
                let block = world.resolve_block(&storage.block);
                Drawf::selected(
                    draw,
                    storage.tile_x(),
                    storage.tile_y(),
                    block.size,
                    block.offset,
                    Pal::ACCENT,
                    &selection,
                );
            }
        }
    }
    draw.reset();
}

fn draw_configure_base(world: &World, building: &crate::world::Building, draw: &mut DrawList) {
    let radius =
        world.resolve_block(&building.block).size as f32 * crate::world::TILE_SIZE / 2.0 + 1.0;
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
    let logic = world
        .processors
        .definitions
        .get(&building.block.object_id())
        .map(|def| def.borrow());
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
            definition
                .valid_link(building, world, Some(target), rules)
                .then_some((link, target))
        });
        for (_, target) in targets.clone() {
            let radius = world.resolve_block(&target.block).size as f32 * crate::world::TILE_SIZE
                / 2.0
                + 1.0;
            Drawf::square(
                draw,
                target.x,
                target.y,
                radius,
                45.0,
                Pal::PLACE,
                Pal::GRAY,
                1.0,
            );
        }
        // Draw all names after the outlines, as in LogicBuild.drawConfigure.
        for (link, target) in targets {
            super::building_select_base::draw_place_text(
                world.resolve_block(&target.block),
                target.tile_x(),
                target.tile_y(),
                &link.name,
                true,
                pixelate,
                ui_scale,
                draw,
                &mut measure,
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
        if let LogisticsBlock::MassDriver(config) = &*config {
            let state = crate::world::blocks::distribution::MassDriver::state(world, building.tile)
                .unwrap();
            state.draw_configure(config, world, units, building, world.time, draw);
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
    if let Some(definition) = world.payloads.definitions.get(&building.block.object_id()) {
        let definition = definition.borrow();
        if let crate::world::blocks::payloads::PayloadDefinition::Extra(
            crate::world::blocks::payloads::extra_runtime::PayloadExtraDefinition::MassDriver(
                config,
            ),
        ) = &*definition
        {
            let state = crate::ui::dialogs::building_view::payload_state(world, units, reference);
            let crate::world::blocks::payloads::PayloadState::Extra(
                crate::world::blocks::payloads::extra_runtime::PayloadExtraState::MassDriver(
                    driver_state,
                ),
            ) = state
            else {
                unreachable!()
            };
            driver_state.draw_configure(config, world, units, building, world.time, draw);
            return true;
        }
    }
    // BuildingComp.drawConfigure is inherited by the ordinary configurable
    // blocks (Core, LandingPad, UnitFactory, Constructor, PayloadRouter,
    // Message/Canvas/Light, and the remaining selector panels).
    draw_configure_base(world, building, draw);
    true
}
