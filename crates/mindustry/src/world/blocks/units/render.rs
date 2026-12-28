// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
// Source: core/src/mindustry/world/blocks/units/UnitBlock.java
// Source: core/src/mindustry/world/Block.java
use super::{
    UnitDefinition, UnitState,
    unit_assembler::{UnitAssembler, UnitAssemblerBuild},
};
use crate::{
    ai::types::ControllerState,
    arc::math::Mathf,
    core::World,
    ctype::ModOrigin,
    entities::unit_world::UnitWorld,
    game::GameState,
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    world::{
        Block, Building, TILE_SIZE,
        blocks::payloads::{
            Payload,
            render::{PayloadDraw, base_icons, blends, draw_base, draw_block_payload},
        },
        draw::{DrawBehavior, DrawDefault, PlanContext, sprite},
    },
};

impl UnitDefinition {
    fn region(&self, block: &Block, suffix: &str, regions: &impl RegionSource) -> TextureRegion {
        let origin = match &block.minfo.origin {
            Some(ModOrigin::Mod { name, .. }) => Some(name.as_str()),
            _ => None,
        };
        self.payload_block()
            .factory_region(block, suffix, origin, regions)
    }
    pub fn generated_icons(
        &self,
        block: &Block,
        regions: &impl RegionSource,
    ) -> Vec<TextureRegion> {
        let mut icons = vec![regions.region(&block.name)];
        match self {
            Self::Block(_) => return base_icons(block, regions),
            Self::Factory(_) => icons.push(self.region(block, "-out", regions)),
            Self::Reconstructor(_) => {
                icons.push(self.region(block, "-in", regions));
                icons.push(self.region(block, "-out", regions));
            }
            Self::Assembler(_) => {
                icons.push(regions.region(&format!("{}-side1", block.name)));
            }
            Self::AssemblerModule(_) => {}
        }
        icons.push(self.region(block, "-top", regions));
        icons
    }
    pub fn draw_plan(
        &self,
        context: &PlanContext<'_>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let block = context.block;
        let rotation = context.rotation as f32 * 90.0;
        if !matches!(self, Self::Block(_)) {
            sprite(
                draw,
                &regions.region(&block.name),
                context.x,
                context.y,
                0.0,
            );
        }
        match self {
            Self::Block(_) => return DrawDefault.draw_plan(context, regions, draw),
            Self::Factory(_) | Self::Reconstructor(_) => {
                if matches!(self, Self::Reconstructor(_)) {
                    sprite(
                        draw,
                        &self.region(block, "-in", regions),
                        context.x,
                        context.y,
                        rotation,
                    );
                }
                sprite(
                    draw,
                    &self.region(block, "-out", regions),
                    context.x,
                    context.y,
                    rotation,
                );
            }
            Self::Assembler(_) => sprite(
                draw,
                &side_region(block, context.rotation, regions),
                context.x,
                context.y,
                rotation,
            ),
            Self::AssemblerModule(_) => draw_side_region(
                draw,
                block,
                &side_region(block, context.rotation, regions),
                context.x,
                context.y,
                context.rotation,
            ),
        }
        sprite(
            draw,
            &self.region(block, "-top", regions),
            context.x,
            context.y,
            0.0,
        );
    }
    pub fn draw(
        &self,
        state: &mut UnitState,
        world: &World,
        building: &Building,
        units: &UnitWorld,
        game: &GameState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        payload_draw: &mut impl PayloadDraw,
    ) {
        let block = world.resolve_block(&building.block);
        if let (Self::Block(_), UnitState::Block(state)) = (self, &mut *state) {
            draw_base(building, block, regions, draw);
            state.payload.draw_team_top();
            return;
        }
        let (x, y, rotation) = (building.x, building.y, building.rotation as f32 * 90.0);
        sprite(draw, &regions.region(&block.name), x, y, 0.0);
        let draw_payload = match (self, &mut *state) {
            (Self::Factory(config), UnitState::Factory(state)) => {
                sprite(draw, &self.region(block, "-out", regions), x, y, rotation);
                if state.current_plan != -1 {
                    let plan = &config.plans[state.current_plan as usize];
                    draw.z = Layer::BLOCK_OVER;
                    Drawf::construct_building(
                        draw,
                        building,
                        &payload_draw.unit_full_icon(plan.unit),
                        Pal::ACCENT,
                        rotation - 90.0,
                        state.unit.progress / plan.time,
                        state.unit.speed_scale,
                        state.unit.time,
                        block.size as f32 * TILE_SIZE - 4.0,
                    );
                }
                state.unit.payload.pay_rotation = rotation;
                true
            }
            (Self::Reconstructor(config), UnitState::Reconstructor(state)) => {
                let mut connected = false;
                for direction in 0..4 {
                    if blends(world, building, block, direction) && direction != building.rotation {
                        sprite(
                            draw,
                            &self.region(block, "-in", regions),
                            x,
                            y,
                            (direction * 90 - 180) as f32,
                        );
                        connected = true;
                    }
                }
                if !connected {
                    sprite(draw, &self.region(block, "-in", regions), x, y, rotation);
                }
                sprite(draw, &self.region(block, "-out", regions), x, y, rotation);
                if state.is_constructing(config, building.team, units, game)
                    && state.unit.payload.has_arrived()
                {
                    let Payload::Unit(payload) = state.unit.payload.payload.as_ref().unwrap()
                    else {
                        unreachable!("Reconstructor owns a unit payload");
                    };
                    draw.z = Layer::BLOCK_OVER;
                    draw.color.a = 1.0 - state.unit.progress / config.construct_time;
                    sprite(
                        draw,
                        &payload_draw.unit_full_icon(payload.unit.type_id),
                        x,
                        y,
                        payload.unit.rotation - 90.0,
                    );
                    draw.reset();
                    Drawf::construct_building(
                        draw,
                        building,
                        &payload_draw.unit_full_icon(config.upgrade(payload.unit.type_id).unwrap()),
                        Pal::ACCENT,
                        payload.unit.rotation - 90.0,
                        state.unit.progress / config.construct_time,
                        state.unit.speed_scale,
                        state.unit.time,
                        block.size as f32 * TILE_SIZE - 4.0,
                    );
                    false
                } else {
                    true
                }
            }
            (Self::Assembler(config), UnitState::Assembler(state)) => {
                draw_assembler(
                    self,
                    config,
                    state,
                    world,
                    building,
                    units,
                    regions,
                    draw,
                    payload_draw,
                );
                return;
            }
            (Self::AssemblerModule(_), UnitState::AssemblerModule(state)) => {
                for direction in 0..4 {
                    if blends(world, building, block, direction) && direction != building.rotation {
                        draw_side_region(
                            draw,
                            block,
                            &self.region(block, "-in", regions),
                            x,
                            y,
                            direction - 2,
                        );
                    }
                }
                draw_side_region(
                    draw,
                    block,
                    &side_region(block, building.rotation, regions),
                    x,
                    y,
                    building.rotation,
                );
                state.payload.pay_rotation = rotation;
                true
            }
            _ => unreachable!("unit definition matches state"),
        };
        if draw_payload {
            draw.z = Layer::BLOCK_OVER;
            draw_block_payload(building, state.base_mut(), draw, payload_draw);
        }
        draw.z = Layer::BLOCK_OVER + 0.1;
        sprite(draw, &self.region(block, "-top", regions), x, y, 0.0);
    }
}

fn draw_assembler(
    definition: &UnitDefinition,
    config: &UnitAssembler,
    state: &mut UnitAssemblerBuild,
    world: &World,
    building: &Building,
    units: &UnitWorld,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    payload_draw: &mut impl PayloadDraw,
) {
    let (x, y, rotation) = (building.x, building.y, building.rotation as f32 * 90.0);
    let block = world.resolve_block(&building.block);
    for direction in 0..4 {
        if blends(world, building, block, direction) && direction != building.rotation {
            sprite(
                draw,
                &definition.region(block, "-in", regions),
                x,
                y,
                (direction * 90 - 180) as f32,
            );
        }
    }
    sprite(
        draw,
        &side_region(block, building.rotation, regions),
        x,
        y,
        rotation,
    );
    draw.z = Layer::BLOCK_OVER;
    state.payload.pay_rotation = rotation;
    draw_block_payload(building, &mut state.payload, draw, payload_draw);
    draw.z = Layer::BLOCK_OVER + 0.1;
    sprite(draw, &definition.region(block, "-top", regions), x, y, 0.0);
    if building.tile_ref() == &world.empty_tile_ref() {
        return;
    }

    if state.drone_warmup > 0.001 {
        draw.z = Layer::BLOCK_OVER + 0.2;
        Drawf::construct_building(
            draw,
            building,
            &payload_draw.unit_full_icon(config.drone_type),
            Pal::ACCENT,
            0.0,
            state.drone_progress,
            state.drone_warmup,
            state.total_drone_progress,
            14.0,
        );
    }
    let spawn = config.spawn_position(block, building);
    let plan = state.plan(config);
    let unit_type = units.unit_type(plan.unit);
    let icon = payload_draw.unit_full_icon(plan.unit);

    draw.z = Layer::BLOCK_BUILDING;
    draw.color = Pal::ACCENT;
    draw.color.a = state.warmup;
    draw.block_build(
        icon.name.clone(),
        [spawn.x, spawn.y],
        [
            icon.width * icon.scale * draw.scale[0],
            icon.height * icon.scale * draw.scale[1],
        ],
        rotation - 90.0,
        Mathf::clamp(state.progress + 0.05),
        world.time,
        state.warmup,
    );
    draw.reset();

    draw.z = Layer::BUILD_BEAM;
    draw.mix = Pal::ACCENT;
    draw.mix.lerp(Pal::REMOVE, state.invalid_warmup);
    draw.mix.a = 1.0;
    draw.color.a = state.power_warmup.min(state.same_type_warmup);
    sprite(draw, &icon, spawn.x, spawn.y, rotation - 90.0);
    draw.color.a = (1.0 - state.invalid_warmup).min(state.warmup);
    for reference in &state.units {
        let unit = units.resolve_ref(world, reference, None);
        let Some(ControllerState::Assembler(ai)) = units.controller_ref(world, reference) else {
            unreachable!("Assembler drones have an AssemblerAI controller");
        };
        if !ai.in_position(unit) {
            continue;
        }
        let beam_offset = units.unit_type(unit.type_id).build_beam_offset;
        Drawf::build_beam(
            draw,
            unit.x + Mathf::cos_deg(unit.rotation) * beam_offset,
            unit.y + Mathf::sin_deg(unit.rotation) * beam_offset,
            spawn.x,
            spawn.y,
            unit_type.hit_size / 2.0,
            payload_draw.animate_shields(),
        );
    }
    let radius = unit_type.hit_size / 2.0;
    draw.rect(
        spawn.x - radius,
        spawn.y - radius,
        radius * 2.0,
        radius * 2.0,
    );
    draw.reset();

    draw.z = Layer::BUILD_BEAM;
    let half_size = config.area_size as f32 * TILE_SIZE / 2.0;
    draw.stroke = 2.0;
    draw.color = Pal::ACCENT;
    draw.color.a = state.power_warmup;
    Drawf::dash_rect_basic(
        draw,
        spawn.x - half_size,
        spawn.y - half_size,
        half_size * 2.0,
        half_size * 2.0,
    );
    draw.reset();
    if state.invalid_warmup > 0.0 {
        draw.stroke = 2.0;
        draw.color = Pal::ACCENT;
        draw.color.lerp(Pal::REMOVE, state.invalid_warmup);
        draw.color.a = state.invalid_warmup;
        Drawf::dash_square_basic(draw, spawn.x, spawn.y, unit_type.hit_size + 9.0);
    }
    draw.reset();
}

fn side_region(block: &Block, rotation: i32, regions: &impl RegionSource) -> TextureRegion {
    regions.region(&format!(
        "{}-side{}",
        block.name,
        if rotation >= 2 { 2 } else { 1 }
    ))
}

fn draw_side_region(
    draw: &mut DrawList,
    block: &Block,
    region: &TextureRegion,
    x: f32,
    y: f32,
    rotation: i32,
) {
    let (dx, dy) =
        [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][rotation.rem_euclid(4) as usize];
    let offset = block.size as f32 * TILE_SIZE / 2.0 - region.width / 2.0 * region.scale;
    sprite(
        draw,
        region,
        x + dx * offset,
        y + dy * offset,
        rotation as f32 * 90.0,
    );
}
