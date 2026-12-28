// Source: core/src/mindustry/world/Block.java (drawPlace, drawPlaceText)
// Source: core/src/mindustry/world/blocks/{defense,distribution,logic,payloads,power,storage,units}
use crate::{
    EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{
            Mathf,
            geom::{Geometry, Rect},
        },
        util::strings,
    },
    core::World,
    entities::UnitCombatAccess,
    game::Team,
    graphics::{
        DrawList, Drawf, Pal,
        draw::{FontKind, RegionSource, align},
        drawf::line_poly,
        schematic_renderer::PlanRenderOptions,
    },
    ui::Bundle,
    world::{
        Block, Building, TILE_SIZE,
        blocks::{
            defense::runtime::DefenseBlock,
            distribution::runtime::LogisticsBlock,
            logic::runtime::LogicDefinition,
            payloads::{PayloadDefinition, PayloadExtraDefinition},
            power::beam_placement,
            production::runtime::attribute_sum,
            units::{CargoDefinition, UnitDefinition},
        },
        build::{Build, BuildContext},
    },
};

/// Cursor preview in world coordinates. The host measures the same outline
/// font used by the renderer at FontData scale 1 / 4 / Scl.
pub struct BlockPlacement<'a> {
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

impl BlockPlacement<'_> {
    pub(crate) fn center(&self) -> (f32, f32) {
        (
            self.x as f32 * TILE_SIZE + self.block.offset,
            self.y as f32 * TILE_SIZE + self.block.offset,
        )
    }

    pub(crate) fn text(&self, draw: &mut DrawList, text: &str, valid: bool) -> f32 {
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

    pub(crate) fn speed(&self, draw: &mut DrawList, key: &str, rate: f32, decimals: i32) -> f32 {
        self.text(
            draw,
            &self.bundle.format(key, &[&strings::fixed(rate, decimals)]),
            self.valid,
        )
    }

    pub fn draw_place(
        &self,
        context: &BuildContext<'_>,
        access: &UnitCombatAccess<'_>,
        team: TeamId,
        selected: Option<&Building>,
        options: PlanRenderOptions,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let world = self.world;
        let block = self.block;
        let reference = block.reference();
        let id = reference.object_id();
        let (x, y) = (self.x, self.y);
        let links = |draw: &mut DrawList| {
            beam_placement::draw_potential_links(
                world,
                access,
                block,
                team,
                x,
                y,
                options.laser_opacity,
                regions,
                &options.lod,
                draw,
            );
        };
        if let Some(definition) = world.production.blocks.get(&id) {
            self.draw_production(&definition.borrow(), regions, draw, links);
            return;
        }
        // The power nodes, cores and processors replace Block.drawPlace;
        // all other non-production overrides invoke it before their own pass.
        let logistics = world.logistics.definition(&reference);
        if let Some(LogisticsBlock::BeamNode(config)) = logistics.as_deref() {
            beam_placement::draw_place(world, access, block, config.range, team, x, y, draw);
            return;
        }
        if let Some(node) = logistics.as_deref().and_then(LogisticsBlock::power_node) {
            node.draw_place(
                world,
                access,
                block,
                team,
                x,
                y,
                options.laser_opacity,
                regions,
                &options.lod,
                draw,
            );
            return;
        }
        if let Some(LogisticsBlock::Core(core)) = logistics.as_deref() {
            if world.tile(x, y).is_some()
                && !Build::can_place_on(context, &reference, team, x, y, self.rotation)
            {
                let rules = &context.state.rules;
                let key = if core.is_first_tier {
                    "bar.corefloor"
                } else if rules.infinite_resources
                    || Team::get(team as i32)
                        .core(&context.state.teams, world, context.units)
                        .is_some_and(|core| {
                            core.items
                                .as_ref()
                                .unwrap()
                                .has_stacks(&block.requirements, rules.build_cost_multiplier)
                        })
                {
                    "bar.corereq"
                } else {
                    "bar.noresources"
                };
                self.text(draw, self.bundle.get(key).unwrap(), self.valid);
            }
            return;
        }
        let logic = world.processors.definitions.get(&id).map(|d| d.borrow());
        if let Some(LogicDefinition::Processor(config)) = logic.as_deref() {
            if !block.privileged {
                let (x, y) = self.center();
                Drawf::circles(draw, x, y, config.range, Pal::ACCENT);
            }
            return;
        }

        links(draw);
        if let Some(logistics) = logistics.as_deref() {
            if let Some(bridge) = logistics.direction_bridge() {
                // The last boolean is DirectionBridge's "line" parameter, not validity.
                bridge.draw_place(world, block, team, x, y, self.rotation, true, draw);
            } else if let Some(bridge) = logistics.item_bridge() {
                bridge.draw_place(world, access, block, x, y, regions, draw);
            } else if let LogisticsBlock::MassDriver(driver) = logistics {
                driver.draw_place(block, x, y, selected, world.time, draw);
            } else if let LogisticsBlock::ThermalGenerator(generator) = logistics {
                if generator.display_efficiency {
                    let sum = attribute_sum(world, x, y, block, Some(generator.attribute));
                    self.speed(
                        draw,
                        "bar.efficiency",
                        sum * 100.0 * generator.display_efficiency_scale,
                        1,
                    );
                }
            }
        } else if let Some(LogicDefinition::Light(config)) = logic.as_deref() {
            config.draw_place(block, x, y, draw);
        } else if let Some(turret) = world.defense.base_turret_config(&reference) {
            world.defense.draw_base_turret_place(
                &turret,
                block,
                x,
                y,
                context.state.rules.fog,
                draw,
            );
        } else if let Some(definition) = world.defense.blocks.get(&id) {
            self.draw_defense(&definition.borrow(), team, regions, draw);
        } else if let Some(definition) = world.payloads.definitions.get(&id) {
            match &*definition.borrow() {
                PayloadDefinition::Extra(PayloadExtraDefinition::MassDriver(driver)) => {
                    driver.draw_place(block, x, y, selected, world.time, draw);
                }
                PayloadDefinition::Conveyor(_) | PayloadDefinition::Router(_) => {
                    self.draw_payload_neighbors(regions, draw);
                }
                PayloadDefinition::Units(UnitDefinition::Assembler(assembler)) => {
                    let (cx, cy) = self.center();
                    let rect = assembler.get_rect(block, cx, cy, self.rotation);
                    let color = if self.valid { Pal::ACCENT } else { Pal::REMOVE };
                    Drawf::dash_rect(draw, color, rect.x, rect.y, rect.width, rect.height);
                }
                PayloadDefinition::Units(UnitDefinition::AssemblerModule(module)) => {
                    let (cx, cy) = self.center();
                    if let Some(link) = module.get_link(world, block, team, cx, cy, self.rotation) {
                        let linked = world.resolve_building_ref(access, &link, None);
                        Self {
                            block: world.resolve_block(&linked.block),
                            x: linked.tile_x(),
                            y: linked.tile_y(),
                            rotation: linked.rotation,
                            valid: true,
                            ..*self
                        }
                        .draw_place(context, access, team, selected, options, regions, draw);
                    }
                }
                _ => {}
            }
        } else if let Some(definition) = world.cargo.definitions.get(&id) {
            if let CargoDefinition::Loader(loader) = &*definition.borrow() {
                if !loader.can_place_on(context.units, context.state, team) {
                    self.text(
                        draw,
                        self.bundle.get("bar.cargounitcap").unwrap(),
                        self.valid,
                    );
                }
            }
        }
    }

    fn draw_defense(
        &self,
        config: &DefenseBlock,
        team: TeamId,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let (x, y) = self.center();
        let world = self.world;
        match config {
            DefenseBlock::RepairTower(tower) => tower.draw_place(self.block, self.x, self.y, draw),
            DefenseBlock::RepairTurret(turret) => {
                turret.draw_place(self.block, self.x, self.y, draw)
            }
            DefenseBlock::Radar(_) => Drawf::dash_circle(
                draw,
                x,
                y,
                self.block.fog_radius as f32 * TILE_SIZE,
                Pal::ACCENT,
            ),
            DefenseBlock::Shockwave(tower) => {
                Drawf::dash_circle(draw, x, y, tower.range, tower.wave_color);
            }
            DefenseBlock::BaseShield(shield) => {
                Drawf::dash_circle(draw, x, y, shield.radius, Team::get(team as i32).color);
            }
            DefenseBlock::Force(force) => {
                for (stroke, color) in [(3.0, Pal::GRAY), (1.0, Team::get(team as i32).color)] {
                    draw.stroke = stroke;
                    draw.color = color;
                    line_poly(draw, x, y, force.sides, force.radius, force.shield_rotation);
                }
                draw.color = Color::WHITE;
            }
            DefenseBlock::Regen(regen) => {
                let size = regen.range as f32 * TILE_SIZE;
                Drawf::dash_square(draw, regen.base_color, x, y, size);
                let mut area = Rect::default();
                area.set_centered_square(x, y, size);
                let buildings = world
                    .block_indexer
                    .each_block_rect(world, team, area, |_| true);
                self.highlight(buildings, regen.base_color, regions, draw);
            }
            DefenseBlock::Mend(_) | DefenseBlock::Overdrive(_) => {
                let (range, color, overdrive) = match config {
                    DefenseBlock::Mend(mend) => (mend.range, mend.base_color, false),
                    DefenseBlock::Overdrive(booster) => (booster.range, booster.base_color, true),
                    _ => unreachable!(),
                };
                Drawf::dash_circle(draw, x, y, range, color);
                let buildings =
                    world
                        .block_indexer
                        .each_block(world, Some(team), x, y, range, |other| {
                            !overdrive || world.resolve_block(&other.block).can_overdrive
                        });
                self.highlight(buildings, color, regions, draw);
            }
            _ => {}
        }
    }

    fn highlight(
        &self,
        buildings: Vec<EntityId>,
        mut color: Color,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        color.a = Mathf::absin(self.world.time, 4.0, 1.0);
        let select = regions.region("block-select");
        for id in buildings {
            let building = &self.world.buildings[&id];
            let block = self.world.resolve_block(&building.block);
            Drawf::selected(
                draw,
                building.tile_x(),
                building.tile_y(),
                block.size,
                block.offset,
                color,
                &select,
            );
        }
    }

    fn draw_payload_neighbors(&self, regions: &impl RegionSource, draw: &mut DrawList) {
        for i in 0..4 {
            let direction = Geometry::d4(i);
            let x = self.x + direction.x * self.block.size;
            let y = self.y + direction.y * self.block.size;
            let Some(building) = self.world.build(x, y) else {
                continue;
            };
            let block = self.world.resolve_block(&building.block);
            if building.tile_x() == x
                && building.tile_y() == y
                && block.outputs_payload
                && block.size == self.block.size
                && (i == self.rotation || block.rotate && i == (building.rotation + 2) % 4)
            {
                Drawf::selected(
                    draw,
                    x,
                    y,
                    block.size,
                    block.offset,
                    Team::get(building.team as i32).color,
                    &regions.region("block-select"),
                );
            }
        }
    }
}
