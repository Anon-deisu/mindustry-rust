// Source: core/src/mindustry/input/DesktopInput.java (selected block drawPlace)
// Source: core/src/mindustry/input/InputHandler.java (drawOverlapCheck)
// Source: core/src/mindustry/world/Block.java and the drawPlace overrides below.
use crate::renderer::Renderer;
use mindustry::{
    EntityId,
    ai::block_indexer::BuildingIndexContext,
    arc::{graphics::Color, math::{Mathf, Rect, Vec2, geom::Geometry}},
    core::{Logic, World},
    ctype::ContentRef,
    entities::{UnitCombatAccess, UnitWorld},
    game::Team,
    graphics::{DrawList, Drawf, Layer, Lod, Pal, draw::RegionSource},
    input::{DesktopInput, PlaceMode},
    ui::fragments::block_config_fragment::BlockConfigFragment,
    world::{
        TILE_SIZE,
        blocks::{
            construction_lifecycle::bridge_placement,
            defense::{runtime::DefenseBlock, turrets::base_turret::BaseTurret},
            distribution::runtime::LogisticsBlock,
            logic::runtime::LogicDefinition,
            payloads::{PayloadDefinition, extra_runtime::PayloadExtraDefinition},
            power::beam_placement,
            units::UnitDefinition,
        },
        build::{Build, BuildEnvironment},
    },
};

/// Range/coverage rendering is separate from the BuildPlan body: it is called
/// for the held block even at invalid positions, but not while drawing a line.
pub fn draw_place(
    logic: &mut Logic,
    input: &DesktopInput,
    player_id: EntityId,
    config_ui: &BlockConfigFragment,
    renderer: &Renderer,
    lod: &Lod,
    laser_opacity: f32,
    draw: &mut DrawList,
) {
    let player = logic.players.player(player_id);
    if input.mode == PlaceMode::Placing
        || player.dead(&logic.world, &logic.units)
        || !player.is_builder(&logic.world, &logic.units)
    {
        return;
    }
    let Some(reference) = &input.handler.block else { return; };
    let block = logic.world.resolve_block(reference);
    let rotation = if !block.rotate && block.lock_rotation { 0 } else { input.handler.rotation };
    let visibility = logic.build_visibility();
    let environment = BuildEnvironment {
        state: &logic.state, fog: &logic.fog, visibility: &visibility,
        advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(),
        sun_id: mindustry::content::Planets::SUN,
    };
    let valid = input.handler.valid_place(
        &environment.context(&logic.world, &logic.units), player,
        input.cursor_x, input.cursor_y, reference, rotation, false,
    );
    draw.z = Layer::PLANS;
    draw_place_at(
        logic, reference, input.cursor_x, input.cursor_y, rotation,
        valid, player_id, config_ui, renderer, lod, laser_opacity, draw,
    );
    draw_bridge_place(logic, reference, input.cursor_x, input.cursor_y, renderer, draw);
    draw_overlap_check(
        logic, reference, input.cursor_x, input.cursor_y, valid, player_id, renderer, draw,
    );
}

/// ItemBridge.drawPlace follows Block.drawPlace, including for LiquidBridge.
fn draw_bridge_place(
    logic: &mut Logic,
    reference: &ContentRef,
    x: i32,
    y: i32,
    renderer: &Renderer,
    draw: &mut DrawList,
) {
    let world = &logic.world;
    let access = UnitCombatAccess::new(&mut logic.units);
    let Some((range, link)) = bridge_placement(world, &access, reference, x, y) else { return; };
    let (wx, wy) = (x as f32 * TILE_SIZE, y as f32 * TILE_SIZE);
    let start = TILE_SIZE / 2.0 + 2.0;
    let end = range as f32 * TILE_SIZE;
    for dir in Geometry::D4 {
        let (dx, dy) = (dir.x as f32, dir.y as f32);
        Drawf::dash_line_auto(
            draw, Pal::PLACING,
            wx + dx * start, wy + dy * start,
            wx + dx * end, wy + dy * end,
        );
    }
    draw.reset();

    let Some(link) = link else { return; };
    let link = world.resolve_tile(&link);
    let dx = (link.x as i32 - x).abs();
    let dy = (link.y as i32 - y).abs();
    if dx + dy <= 1 {
        return;
    }
    let width = if dx == 0 { TILE_SIZE } else { (dx - 1) as f32 * TILE_SIZE };
    let height = if dy == 0 { TILE_SIZE } else { (dy - 1) as f32 * TILE_SIZE };
    let left = (wx + link.worldx() - width) / 2.0;
    let bottom = (wy + link.worldy() - height) / 2.0;
    draw.color = Pal::PLACING;
    // Arc Lines.rect draws the four strips inside the rectangle.
    draw.rect(left, bottom, width, 1.0);
    draw.rect(left, bottom + height, width, -1.0);
    draw.rect(left + width, bottom, -1.0, height);
    draw.rect(left, bottom, 1.0, height);

    let rotation = link.absolute_relative_to(x, y, world.resolve_block(&link.block).size) as i32;
    let dir = Geometry::d4(rotation);
    let arrow = renderer.region("bridge-arrow");
    draw.sprite(
        &arrow.name,
        link.worldx() + dir.x as f32 * TILE_SIZE,
        link.worldy() + dir.y as f32 * TILE_SIZE,
        arrow.width * arrow.scale, arrow.height * arrow.scale, rotation as f32 * 90.0,
    );
    draw.reset();
}

/// DesktopInput.drawBottom calls InputHandler.drawOverlapCheck after drawPlace.
/// Use the placement validator's blocker, and never reveal an unseen building.
fn draw_overlap_check(
    logic: &Logic,
    reference: &ContentRef,
    x: i32,
    y: i32,
    valid: bool,
    player_id: EntityId,
    renderer: &Renderer,
    draw: &mut DrawList,
) {
    if valid || !logic.state.rules.borrow().place_range_check {
        return;
    }
    let world = &logic.world;
    let block = world.resolve_block(reference);
    let player = logic.players.player(player_id);
    let visibility = logic.build_visibility();
    let environment = BuildEnvironment {
        state: &logic.state, fog: &logic.fog, visibility: &visibility,
        advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(),
        sun_id: mindustry::content::Planets::SUN,
    };
    let Some(id) = Build::enemy_overlap(
        &environment.context(world, &logic.units), block, player.team, x, y,
    ) else { return; };
    let blocker = &world.buildings[&id];
    if !blocker.was_visible {
        return;
    }
    let tile = world.resolve_tile(blocker.tile_ref());
    let tile_block = world.resolve_block(&tile.block);
    Drawf::selected(
        draw, tile.x as i32, tile.y as i32, tile_block.size, tile_block.offset,
        Pal::REMOVE, &renderer.region("block-select"),
    );
    let (wx, wy) = (x as f32 * TILE_SIZE + block.offset, y as f32 * TILE_SIZE + block.offset);
    let mut direction = Vec2::new(wx, wy);
    direction.sub(Vec2::new(blocker.x, blocker.y)).scl(-1.0).nor();
    let own_radius = block.size as f32 * TILE_SIZE / 2.0;
    let other_radius = world.resolve_block(&blocker.block).size as f32 * TILE_SIZE / 2.0;
    Drawf::dash_line_dst(
        draw, Pal::REMOVE,
        wx + direction.x * own_radius, wy + direction.y * own_radius,
        blocker.x - direction.x * other_radius, blocker.y - direction.y * other_radius,
    );
    draw.reset();
}

/// The original block-specific drawPlace dispatch, shared by held desktop
/// blocks and the mobile controller's last selected plan. The caller supplies
/// the selected plan's effective rotation and placement validity.
pub fn draw_place_at(
    logic: &mut Logic,
    reference: &ContentRef,
    x: i32,
    y: i32,
    rotation: i32,
    valid: bool,
    player_id: EntityId,
    config_ui: &BlockConfigFragment,
    renderer: &Renderer,
    lod: &Lod,
    laser_opacity: f32,
    draw: &mut DrawList,
) {
    let player = logic.players.player(player_id);
    let world = &logic.world;
    let block = world.resolve_block(reference);
    let team = player.team;
    let (wx, wy) = (x as f32 * TILE_SIZE + block.offset, y as f32 * TILE_SIZE + block.offset);
    let fog = logic.state.rules.borrow().fog;
    draw.reset();

    // These two subclasses replace Block.drawPlace rather than calling super.
    let logistics = world.logistics.definitions.get(&reference.object_id()).map(|v| v.borrow());
    {
        let access = UnitCombatAccess::new(&mut logic.units);
        if let Some(LogisticsBlock::BeamNode(config)) = logistics.as_deref() {
            beam_placement::draw_place(world, &access, block, config.range, team, x, y, draw);
            return;
        }
        if let Some(config) = logistics.as_deref().and_then(LogisticsBlock::power_node) {
            config.draw_place(world, &access, block, team, x, y, laser_opacity, renderer, lod, draw);
            return;
        }
    }
    let processor = world.processors.definitions.get(&reference.object_id()).map(|v| v.borrow());
    if let Some(LogicDefinition::Processor(config)) = processor.as_deref() {
        if !block.privileged {
            Drawf::circles(draw, wx, wy, config.range, Pal::ACCENT);
        }
        return;
    }

    // Every following range override calls Block.drawPlace first. Its potential
    // links use the real selected definition, not just generic Block instances.
    {
        let access = UnitCombatAccess::new(&mut logic.units);
        beam_placement::draw_potential_links(
            world, &access, block, team, x, y, laser_opacity, renderer, lod, draw,
        );
    }
    let units = &logic.units;
    if let Some(handle) = world.defense.turrets.blocks.get(&reference.object_id()) {
        let config = handle.borrow();
        turret_range(&config.base.base, wx, wy, fog, draw);
        if config.draw_min_range {
            Drawf::dash_circle(draw, wx, wy, config.min_range, Pal::PLACING);
        }
    } else if let Some(handle) = world.defense.turrets.point_blocks.get(&reference.object_id()) {
        turret_range(&handle.borrow().base.base, wx, wy, fog, draw);
    } else if let Some(handle) = world.defense.turrets.tractor_blocks.get(&reference.object_id()) {
        turret_range(&handle.borrow().base, wx, wy, fog, draw);
    } else if let Some(handle) = world.defense.blocks.get(&reference.object_id()) {
        let definition = handle.borrow();
        match &*definition {
            DefenseBlock::BuildTurret(config) => turret_range(&config.base, wx, wy, fog, draw),
            DefenseBlock::RepairTurret(config) => config.draw_place(block, x, y, draw),
            DefenseBlock::RepairTower(config) => config.draw_place(block, x, y, draw),
            DefenseBlock::Mend(config) => {
                Drawf::dash_circle(draw, wx, wy, config.range, config.base_color);
                let context = BuildingIndexContext::new(world, units);
                let nearby = world.block_indexer.each_block(
                    world, &context, Some(team), wx, wy, config.range, |_| true,
                );
                highlight(world, nearby, config.base_color, renderer, draw);
            }
            DefenseBlock::Overdrive(config) => {
                Drawf::dash_circle(draw, wx, wy, config.range, config.base_color);
                let context = BuildingIndexContext::new(world, units);
                let nearby = world.block_indexer.each_block(
                    world, &context, Some(team), wx, wy, config.range,
                    |other| world.resolve_block(&other.block).can_overdrive,
                );
                highlight(world, nearby, config.base_color, renderer, draw);
            }
            DefenseBlock::Force(config) => {
                // Lines.poly takes the exact shield radius; Drawf.poly adds one.
                for (stroke, color) in [(3.0, Pal::GRAY), (1.0, Team::get(team as i32).color)] {
                    draw.stroke = stroke;
                    draw.color = color;
                    mindustry::graphics::drawf::line_poly(
                        draw, wx, wy, config.sides, config.radius, config.shield_rotation,
                    );
                }
                draw.color = Color::WHITE;
            }
            DefenseBlock::Radar(_) => Drawf::dash_circle(draw, wx, wy, block.fog_radius as f32 * TILE_SIZE, Pal::ACCENT),
            DefenseBlock::BaseShield(config) => Drawf::dash_circle(draw, wx, wy, config.radius, Team::get(team as i32).color),
            DefenseBlock::Regen(config) => {
                let size = config.range as f32 * TILE_SIZE;
                Drawf::dash_square(draw, config.base_color, wx, wy, size);
                let context = BuildingIndexContext::new(world, units);
                let nearby = world.block_indexer.each_block_rect(
                    world, &context, team, Rect::new(wx - size / 2.0, wy - size / 2.0, size, size), |_| true,
                );
                highlight(world, nearby, config.base_color, renderer, draw);
            }
            DefenseBlock::Shockwave(config) => Drawf::dash_circle(draw, wx, wy, config.range, config.wave_color),
            _ => {}
        }
    } else if let Some(LogicDefinition::Light(config)) = processor.as_deref() {
        config.draw_place(block, x, y, draw);
    } else if let Some(LogisticsBlock::MassDriver(config)) = logistics.as_deref() {
        config.draw_place(block, x, y, configured_building(world, units, config_ui), world.time, draw);
    } else if let Some(handle) = world.payloads.definitions.get(&reference.object_id()) {
        let definition = handle.borrow();
        match &*definition {
            PayloadDefinition::Extra(PayloadExtraDefinition::MassDriver(config)) => {
                config.draw_place(block, x, y, configured_building(world, units, config_ui), world.time, draw);
            }
            PayloadDefinition::Units(UnitDefinition::Assembler(config)) => {
                let rect = config.get_rect(block, wx, wy, rotation);
                Drawf::dash_rect(draw, if valid { Pal::ACCENT } else { Pal::REMOVE }, rect.x, rect.y, rect.width, rect.height);
            }
            PayloadDefinition::Units(UnitDefinition::AssemblerModule(config)) => {
                if let Some(reference) = config.get_link(world, block, team, wx, wy, rotation) {
                    let linked = world.resolve_building_ref(units, &reference, None);
                    let linked_definition = world.payloads.definitions[&linked.block.object_id()].borrow();
                    let PayloadDefinition::Units(UnitDefinition::Assembler(assembler)) = &*linked_definition else { unreachable!() };
                    let rect = assembler.get_rect(world.resolve_block(&linked.block), linked.x, linked.y, linked.rotation);
                    Drawf::dash_rect(draw, Pal::ACCENT, rect.x, rect.y, rect.width, rect.height);
                }
            }
            _ => {}
        }
    }
    draw.reset();
}

fn turret_range(config: &BaseTurret, x: f32, y: f32, fog: bool, draw: &mut DrawList) {
    Drawf::dash_circle(draw, x, y, config.range, Pal::PLACING);
    if config.fog_radius_multiplier < 0.99 && fog {
        Drawf::dash_circle(draw, x, y, config.range * config.fog_radius_multiplier, Pal::LIGHTISH_GRAY);
    }
}

fn highlight(world: &World, ids: Vec<EntityId>, mut color: Color, renderer: &Renderer, draw: &mut DrawList) {
    color.a = Mathf::absin(world.time, 4.0, 1.0);
    let selected = renderer.region("block-select");
    for id in ids {
        let building = &world.buildings[&id];
        let block = world.resolve_block(&building.block);
        let tile = world.resolve_tile(building.tile_ref());
        Drawf::selected(draw, tile.x as i32, tile.y as i32, block.size, block.offset, color, &selected);
    }
}

fn configured_building<'a>(world: &'a World, units: &'a UnitWorld, ui: &BlockConfigFragment) -> Option<&'a mindustry::world::Building> {
    if !ui.is_shown() { return None; }
    ui.selected_reference().map(|reference| world.resolve_building_ref(units, reference, None))
}
