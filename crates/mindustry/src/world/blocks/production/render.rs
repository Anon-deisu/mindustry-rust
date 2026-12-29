// Source: core/src/mindustry/world/blocks/production/Drill.java
// Source: core/src/mindustry/world/blocks/production/BeamDrill.java
// Source: core/src/mindustry/world/blocks/production/BurstDrill.java
// Source: core/src/mindustry/world/blocks/production/SolidPump.java
// Source: core/src/mindustry/world/blocks/production/Incinerator.java
// Source: core/src/mindustry/world/blocks/production/ItemIncinerator.java
// Source: core/src/mindustry/world/blocks/production/WallCrafter.java
use super::{
    ProductionBlock, ProductionRuntime,
    runtime::{ProductionPayloadState, ProductionState},
};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    core::World,
    ctype::ContentRef,
    graphics::{
        block_renderer::BlockRenderer,
        draw::{BlendMode, DrawList, RegionSource},
        drawf::Drawf,
        layer::Layer,
        light_renderer::{LightRenderer, Lighting},
        lod::Lod,
    },
    world::{
        Building, TILE_SIZE,
        draw::{DrawContext, Drawer, sprite},
    },
};

impl ProductionRuntime {
    pub fn outline_regions(
        &self,
        block: &crate::world::Block,
        regions: &impl RegionSource,
    ) -> Vec<crate::graphics::draw::TextureRegion> {
        let Some(handle) = self.blocks.get(&block.reference().object_id()) else {
            return Vec::new();
        };
        let definition = handle.borrow();
        match definition.crafter() {
            Some(crafter) => crafter.drawer.outline_regions(block, regions),
            None => Vec::new(),
        }
    }

    pub fn generated_icons(
        &self,
        block: &crate::world::Block,
        regions: &impl RegionSource,
    ) -> Option<Vec<crate::graphics::draw::TextureRegion>> {
        let definition = self.blocks.get(&block.reference().object_id())?.borrow();
        if let Some(crafter) = definition.crafter() {
            return Some(crafter.drawer.final_icons(block, regions));
        }
        let suffixes: &[&str] = match &*definition {
            ProductionBlock::Pump(pump) => return Some(pump.drawer.final_icons(block, regions)),
            ProductionBlock::Separator(separator) => {
                return Some(separator.drawer.final_icons(block, regions));
            }
            ProductionBlock::HeatConductor(conductor) => {
                return Some(conductor.drawer.final_icons(block, regions));
            }
            ProductionBlock::Drill(_)
            | ProductionBlock::SolidPump(_)
            | ProductionBlock::Fracker(_) => &["", "-rotator", "-top"],
            ProductionBlock::BurstDrill(_)
            | ProductionBlock::BeamDrill(_)
            | ProductionBlock::WallCrafter(_)
            | ProductionBlock::ItemIncinerator(_) => &["", "-top"],
            ProductionBlock::Incinerator(_) => &[""],
            _ => unreachable!("crafter family handled above"),
        };
        Some(
            suffixes
                .iter()
                .map(|suffix| regions.region(&format!("{}{suffix}", block.name)))
                .collect(),
        )
    }

    /// Drawer.load mutates the same original Block whose icons were loaded.
    pub fn load(world: &mut World, regions: &impl RegionSource) {
        for reference in world.blocks.snapshot_membership() {
            let Some(handle) = world.production.blocks.get(&reference.object_id()) else {
                continue;
            };
            let mut definition = handle.borrow_mut();
            let drawer = match &mut *definition {
                ProductionBlock::Crafter(block) => Some(&mut block.drawer),
                ProductionBlock::AttributeCrafter(block) => Some(&mut block.crafter.drawer),
                ProductionBlock::HeatCrafter(block) => Some(&mut block.crafter.drawer),
                ProductionBlock::HeatProducer(block) => Some(&mut block.crafter.drawer),
                ProductionBlock::Pump(block) => Some(&mut block.drawer),
                ProductionBlock::SolidPump(block) => Some(&mut block.pump.drawer),
                ProductionBlock::Fracker(block) => Some(&mut block.pump.pump.drawer),
                ProductionBlock::Separator(block) => Some(&mut block.drawer),
                ProductionBlock::HeatConductor(block) => Some(&mut block.drawer),
                _ => None,
            };
            if let Some(drawer) = drawer {
                drawer.load(world.blocks.resolve_mut(&reference), regions);
            }
        }
    }

    fn drawer_context<'a>(
        definition: &'a ProductionBlock,
        world: &'a World,
        building: &'a Building,
        state: &'a ProductionState,
        heat_state: Option<&'a crate::world::blocks::heat::runtime::HeatState>,
        lod: &Lod,
    ) -> Option<(&'a Drawer, DrawContext<'a>)> {
        let block = world.resolve_block(&building.block);
        let mut context = DrawContext {
            world,
            building,
            block,
            lod: *lod,
            warmup: 0.0,
            total_progress: 0.0,
            progress: 0.0,
            heat: 0.0,
            heat_fraction: 0.0,
            heat_requirement: 0.0,
            side_heat: [0.0; 4],
            liquid_drop: None,
            output_liquids: &[],
            liquid_output_directions: &[],
        };
        if let Some(crafter) = definition.crafter() {
            let ProductionState::Crafter {
                progress,
                total_progress,
                warmup,
                ..
            } = state
            else {
                unreachable!()
            };
            context.progress = Mathf::clamp(*progress);
            context.total_progress = *total_progress;
            context.warmup = *warmup;
            context.output_liquids = crafter.output_liquids.as_deref().unwrap_or(&[]);
            context.liquid_output_directions = &crafter.liquid_output_directions;
            context.liquid_drop = context.output_liquids.first().map(|stack| stack.liquid);
            match definition {
                ProductionBlock::HeatCrafter(heat) => {
                    let state = heat_state.unwrap();
                    context.heat = state.heat;
                    context.side_heat = state.side_heat;
                    context.heat_requirement = heat.heat_requirement;
                }
                ProductionBlock::HeatProducer(heat) => {
                    context.heat = heat_state.unwrap().heat;
                    context.heat_fraction = context.heat / heat.heat_output;
                }
                _ => {}
            }
            return Some((&crafter.drawer, context));
        }
        let drawer = match definition {
            ProductionBlock::Pump(pump) => {
                let ProductionState::Pump {
                    warmup,
                    total_progress,
                    cons_timer,
                    liquid_drop,
                    ..
                } = state
                else {
                    unreachable!()
                };
                context.warmup = *warmup;
                context.total_progress = *total_progress;
                context.progress = Mathf::clamp(*cons_timer / pump.consume_time);
                context.liquid_drop = *liquid_drop;
                &pump.drawer
            }
            // SolidPump overrides draw(), not PumpBuild.drawLight(). The
            // inherited warmup()/totalProgress() read PumpBuild's fields, not
            // the shadowed SolidPumpBuild.warmup used to spin its rotor.
            ProductionBlock::SolidPump(pump)
            | ProductionBlock::Fracker(super::Fracker { pump, .. }) => {
                let (ProductionState::SolidPump { liquid_drop, .. }
                | ProductionState::Fracker { liquid_drop, .. }) = state
                else {
                    unreachable!()
                };
                context.liquid_drop = *liquid_drop;
                context.progress = Mathf::clamp(0.0 / pump.pump.consume_time);
                &pump.pump.drawer
            }
            ProductionBlock::Separator(separator) => {
                let ProductionState::Separator {
                    warmup,
                    total_progress,
                    progress,
                    ..
                } = state
                else {
                    unreachable!()
                };
                context.warmup = *warmup;
                context.total_progress = *total_progress;
                context.progress = *progress;
                &separator.drawer
            }
            ProductionBlock::HeatConductor(conductor) => {
                let state = heat_state.unwrap();
                context.heat = state.heat;
                context.warmup = state.heat;
                context.side_heat = state.side_heat;
                context.heat_requirement = conductor.visual_max_heat;
                context.heat_fraction = state.heat
                    / conductor.visual_max_heat
                    / if conductor.split_heat { 3.0 } else { 1.0 };
                &conductor.drawer
            }
            _ => return None,
        };
        Some((drawer, context))
    }
    pub fn draws_own_cracks(&self, block: &ContentRef) -> bool {
        self.blocks.get(&block.object_id()).is_some_and(|handle| {
            matches!(
                &*handle.borrow(),
                ProductionBlock::Drill(_)
                    | ProductionBlock::BurstDrill(_)
                    | ProductionBlock::SolidPump(_)
                    | ProductionBlock::Fracker(_)
            )
        })
    }
    pub fn draw(
        &self,
        world: &World,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
    ) -> bool {
        if !self.blocks.contains_key(&building.block.object_id()) {
            return false;
        }
        self.draw_state(
            world,
            building,
            &self.states[&building.id],
            self.heat_states.get(&building.id),
            false,
            regions,
            draw,
            random,
            lod,
        )
    }
    /// Draws the actual carried instance's subclass state. The caller positions
    /// that same Building and retains Payload's source z transform/shadow.
    pub fn draw_payload(
        &self,
        world: &World,
        building: &Building,
        state: &ProductionPayloadState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
    ) -> bool {
        self.draw_state(
            world,
            building,
            &state.state,
            state.heat.as_ref(),
            true,
            regions,
            draw,
            random,
            lod,
        )
    }
    fn draw_state(
        &self,
        world: &World,
        building: &Building,
        state: &ProductionState,
        heat_state: Option<&crate::world::blocks::heat::runtime::HeatState>,
        carried: bool,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
    ) -> bool {
        let Some(handle) = self.blocks.get(&building.block.object_id()) else {
            return false;
        };
        let definition = handle.borrow();
        if !matches!(
            &*definition,
            ProductionBlock::SolidPump(_) | ProductionBlock::Fracker(_)
        ) && let Some((drawer, context)) =
            Self::drawer_context(&definition, world, building, state, heat_state, lod)
        {
            drawer.draw(&context, regions, draw, random);
            return true;
        }
        let block = world.resolve_block(&building.block);
        let (x, y) = (building.x, building.y);
        let region = regions.region(&block.name);
        match &*definition {
            ProductionBlock::Drill(drill) => {
                let ProductionState::Drill {
                    warmup,
                    time_drilled,
                    dominant_item,
                    ..
                } = *state
                else {
                    unreachable!()
                };
                sprite(draw, &region, x, y, 0.0);
                draw.z = Layer::BLOCK_CRACKS;
                BlockRenderer::draw_cracks(building, block, regions, draw);
                draw.z = Layer::BLOCK_AFTER_CRACKS;
                if drill.draw_rim {
                    draw.color = drill.heat_color;
                    draw.color.a = warmup * 0.6 * (0.7 + Mathf::absin(world.time, 3.0, 0.3));
                    draw.blend = BlendMode::Additive;
                    sprite(
                        draw,
                        &regions.region(&format!("{}-rim", block.name)),
                        x,
                        y,
                        0.0,
                    );
                    draw.blend = BlendMode::Normal;
                    draw.color = Color::WHITE;
                }
                let rotator = regions.region(&format!("{}-rotator", block.name));
                if drill.draw_spin_sprite {
                    Drawf::spin_sprite(draw, &rotator, x, y, time_drilled * drill.rotate_speed);
                } else {
                    sprite(draw, &rotator, x, y, time_drilled * drill.rotate_speed);
                }
                sprite(
                    draw,
                    &regions.region(&format!("{}-top", block.name)),
                    x,
                    y,
                    0.0,
                );
                if drill.draw_mine_item {
                    draw_drill_item(world, building, dominant_item, regions, draw);
                }
            }
            ProductionBlock::BurstDrill(burst) => {
                let ProductionState::BurstDrill {
                    smooth_progress,
                    invert_time,
                    dominant_item,
                    ..
                } = *state
                else {
                    unreachable!()
                };
                sprite(draw, &region, x, y, 0.0);
                draw.z = Layer::BLOCK_CRACKS;
                BlockRenderer::draw_cracks(building, block, regions, draw);
                draw.z = Layer::BLOCK;
                sprite(
                    draw,
                    &regions.region(&format!("{}-top", block.name)),
                    x,
                    y,
                    0.0,
                );
                let invert = format!("{}-top-invert", block.name);
                if invert_time > 0.0 && regions.has_region(&invert) {
                    draw.color.a = 1.0 - (1.0 - invert_time).powi(3);
                    sprite(draw, &regions.region(&invert), x, y, 0.0);
                    draw.color = Color::WHITE;
                }
                if burst.drill.draw_mine_item {
                    draw_drill_item(world, building, dominant_item, regions, draw);
                }
                for i in 0..4 {
                    for j in 0..burst.arrows {
                        let alpha = Mathf::clamp(
                            smooth_progress * burst.arrows as f32 - (burst.arrows - 1 - j) as f32,
                        );
                        let angle = (i * 90 + 45) as f32;
                        let distance = j as f32 * burst.arrow_spacing + burst.arrow_offset;
                        let (ax, ay) = (
                            x + Mathf::cos_deg(angle) * distance,
                            y + Mathf::sin_deg(angle) * distance,
                        );
                        draw.z = Layer::BLOCK;
                        draw.color = burst.base_arrow_color;
                        draw.color.lerp(burst.arrow_color, alpha);
                        sprite(
                            draw,
                            &regions.region(&format!("{}-arrow", block.name)),
                            ax,
                            ay,
                            (i * 90) as f32,
                        );
                        draw.color = burst.arrow_color;
                        let blur = format!("{}-arrow-blur", block.name);
                        if regions.has_region(&blur) {
                            draw.z = Layer::BLOCK_ADDITIVE;
                            draw.blend = BlendMode::Additive;
                            draw.color.a = Mathf::pow(alpha, 10.0);
                            sprite(draw, &regions.region(&blur), ax, ay, (i * 90) as f32);
                            draw.blend = BlendMode::Normal;
                            draw.color = Color::WHITE;
                        }
                    }
                }
                draw.color = Color::WHITE;
                let glow = format!("{}-glow", block.name);
                if regions.has_region(&glow) {
                    Drawf::additive(
                        draw,
                        &regions.region(&glow),
                        burst.glow_color,
                        Mathf::pow(smooth_progress, 3.0),
                        x,
                        y,
                        0.0,
                        Layer::BLOCK_ADDITIVE,
                    );
                }
            }
            ProductionBlock::SolidPump(_) | ProductionBlock::Fracker(_) => {
                let pump = match &*definition {
                    ProductionBlock::SolidPump(pump) => pump,
                    ProductionBlock::Fracker(fracker) => &fracker.pump,
                    _ => unreachable!(),
                };
                let pump_time = match *state {
                    ProductionState::SolidPump { pump_time, .. }
                    | ProductionState::Fracker { pump_time, .. } => pump_time,
                    _ => unreachable!(),
                };
                sprite(draw, &region, x, y, 0.0);
                draw.z = Layer::BLOCK_CRACKS;
                BlockRenderer::draw_cracks(building, block, regions, draw);
                draw.z = Layer::BLOCK_AFTER_CRACKS;
                Drawf::liquid(
                    draw,
                    &regions.region(&format!("{}-liquid", block.name)),
                    x,
                    y,
                    building.liquids.as_ref().unwrap().get(pump.result) / block.liquid_capacity,
                    world.liquids[pump.result as usize].color,
                    0.0,
                );
                Drawf::spin_sprite(
                    draw,
                    &regions.region(&format!("{}-rotator", block.name)),
                    x,
                    y,
                    pump_time * pump.rotate_speed,
                );
                sprite(
                    draw,
                    &regions.region(&format!("{}-top", block.name)),
                    x,
                    y,
                    0.0,
                );
            }
            ProductionBlock::Incinerator(incinerator) => {
                sprite(
                    draw,
                    &region,
                    x,
                    y,
                    if block.rotate && block.rotate_draw {
                        building.rotation as f32 * 90.0
                    } else {
                        0.0
                    },
                );
                BlockRenderer::draw_team_top(building, block, regions, draw);
                let ProductionState::Incinerator { heat } = *state else {
                    unreachable!()
                };
                if heat > 0.0 {
                    let alpha =
                        (0.7 + Mathf::absin(world.time, 8.0, 0.3) + random.random_max(0.06) - 0.06)
                            * heat;
                    draw.color = incinerator.flame_color;
                    draw.color.a = alpha;
                    draw.sprite("circle", x, y, 4.0, 4.0, 0.0);
                    draw.color = Color::new(1.0, 1.0, 1.0, heat);
                    draw.sprite("circle", x, y, 2.0, 2.0, 0.0);
                    draw.color = Color::WHITE;
                }
            }
            ProductionBlock::ItemIncinerator(_) => {
                sprite(
                    draw,
                    &region,
                    x,
                    y,
                    if block.rotate && block.rotate_draw {
                        building.rotation as f32 * 90.0
                    } else {
                        0.0
                    },
                );
                BlockRenderer::draw_team_top(building, block, regions, draw);
                let liquid = format!("{}-liquid", block.name);
                if regions.has_region(&liquid) {
                    let module = building.liquids.as_ref().unwrap();
                    let current = module.current();
                    Drawf::liquid(
                        draw,
                        &regions.region(&liquid),
                        x,
                        y,
                        module.get(current) / block.liquid_capacity,
                        world.liquids[current as usize].color,
                        0.0,
                    );
                }
                let top = format!("{}-top", block.name);
                if regions.has_region(&top) {
                    sprite(draw, &regions.region(&top), x, y, 0.0);
                }
            }
            ProductionBlock::WallCrafter(crafter) => {
                let ProductionState::WallCrafter(state) = state else {
                    unreachable!()
                };
                sprite(draw, &region, x, y, 0.0);
                sprite(
                    draw,
                    &regions.region(&format!("{}-top", block.name)),
                    x,
                    y,
                    building.rotation as f32 * 90.0,
                );
                let (dx, dy) =
                    [(0.6, 0.0), (0.0, 0.6), (-0.6, 0.0), (0.0, -0.6)][building.rotation as usize];
                let bs = if building.rotation == 0 || building.rotation == 3 {
                    1.0
                } else {
                    -1.0
                };
                for (index, (cx, cy)) in crafter
                    .scan(
                        block,
                        world,
                        building.tile_x(),
                        building.tile_y(),
                        building.rotation,
                    )
                    .positions
                    .into_iter()
                    .enumerate()
                {
                    let sign = if index >= block.size as usize / 2 && block.size % 2 == 0 {
                        -1.0
                    } else {
                        1.0
                    };
                    let (vx, vy) = ((cx as f32 - dx) * TILE_SIZE, (cy as f32 - dy) * TILE_SIZE);
                    draw.z = Layer::BLOCK_OVER;
                    sprite(
                        draw,
                        &regions.region(&format!("{}-rotator-bottom", block.name)),
                        vx,
                        vy,
                        state.total_time * crafter.rotate_speed * sign * bs,
                    );
                    sprite(
                        draw,
                        &regions.region(&format!("{}-rotator", block.name)),
                        vx,
                        vy,
                        0.0,
                    );
                }
            }
            ProductionBlock::BeamDrill(beam) => {
                draw_beam(world, building, beam, state, regions, draw, lod, carried);
            }
            _ => unreachable!("drawer-backed production types are dispatched above"),
        }
        true
    }
    pub fn draw_light(
        &self,
        world: &World,
        building: &Building,
        regions: &impl RegionSource,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        lod: &Lod,
    ) {
        if !self.blocks.contains_key(&building.block.object_id()) {
            return;
        }
        let definition = self.blocks[&building.block.object_id()].borrow();
        if let Some((drawer, context)) = Self::drawer_context(
            &definition,
            world,
            building,
            &self.states[&building.id],
            self.heat_states.get(&building.id),
            lod,
        ) {
            drawer.draw_light(&context, regions, lights, lighting);
        }
    }
    pub fn draw_payload_light(
        &self,
        world: &World,
        building: &Building,
        state: &ProductionPayloadState,
        regions: &impl RegionSource,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        lod: &Lod,
    ) {
        let Some(handle) = self.blocks.get(&building.block.object_id()) else {
            return;
        };
        let definition = handle.borrow();
        if let Some((drawer, context)) = Self::drawer_context(
            &definition,
            world,
            building,
            &state.state,
            state.heat.as_ref(),
            lod,
        ) {
            drawer.draw_light(&context, regions, lights, lighting);
        }
    }
}

pub(super) fn drill_item_region(
    block: &crate::world::Block,
    regions: &impl RegionSource,
) -> crate::graphics::draw::TextureRegion {
    let name = format!("{}-item", block.name);
    if regions.has_region(&name) {
        regions.region(&name)
    } else {
        regions.region(&format!("drill-item-{}", block.size))
    }
}

fn draw_drill_item(
    world: &World,
    building: &Building,
    dominant_item: Option<crate::ContentId>,
    regions: &impl RegionSource,
    draw: &mut DrawList,
) {
    if let Some(item) = dominant_item {
        let block = world.resolve_block(&building.block);
        draw.color = world.items[item as usize].color;
        sprite(
            draw,
            &drill_item_region(block, regions),
            building.x,
            building.y,
            0.0,
        );
        draw.color = Color::WHITE;
    }
}

// Source: core/src/mindustry/world/blocks/production/BeamDrill.java
fn draw_beam(
    world: &World,
    building: &Building,
    beam: &super::BeamDrill,
    state: &ProductionState,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    lod: &Lod,
    carried: bool,
) {
    let ProductionState::BeamDrill(state) = state else {
        unreachable!()
    };
    let (x, y) = (building.x, building.y);
    let block = world.resolve_block(&building.block);
    let name = &block.name;
    sprite(draw, &regions.region(name), x, y, 0.0);
    sprite(
        draw,
        &regions.region(&format!("{name}-top")),
        x,
        y,
        building.rotation as f32 * 90.0,
    );
    // BeamDrill.draw returns immediately for isPayload after its two sprites.
    if carried {
        return;
    }
    let facing = if state.facing.lasers.is_empty() {
        beam.scan(
            block,
            world,
            building.tile_x(),
            building.tile_y(),
            building.rotation,
        )
    } else {
        state.facing.clone()
    };
    let (dx, dy) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][building.rotation as usize];
    let (ddx, ddy) =
        [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][(building.rotation as usize + 1) % 4];
    let mut random = Rand::new(0);
    for (index, target) in facing.facing.iter().enumerate() {
        let Some(target) = target else {
            continue;
        };
        let tile = world.resolve_tile(&target.tile);
        let Some(item) = super::beam_drill::wall_drop(world, tile) else {
            continue;
        };
        let (px, py) = facing.lasers[index];
        let (tx, ty) = (tile.x as i32, tile.y as i32);
        let (lx, ly) = (
            tx as f32 * TILE_SIZE - dx / 2.0 * TILE_SIZE,
            ty as f32 * TILE_SIZE - dy / 2.0 * TILE_SIZE,
        );
        let width = (beam.laser_width
            + Mathf::absin(
                world.time + index as f32 * 5.0 + (building.id % 9) as f32 * 9.0,
                beam.glow_scl,
                beam.pulse_intensity,
            ))
            * state.warmup;
        draw.z = Layer::POWER - 1.0;
        draw.mix = beam.glow_color;
        draw.mix.a = Mathf::absin(
            world.time + index as f32 * 5.0 + building.id.wrapping_mul(9) as f32,
            beam.glow_scl,
            beam.glow_intensity,
        );
        if (px - tx).abs() + (py - ty).abs() == 0 {
            draw.scale = [width, width];
            if state.boost_warmup < 0.99 {
                draw.color.a = 1.0 - state.boost_warmup;
                sprite(
                    draw,
                    &beam_region(regions, name, "-beam-center", "drill-laser-center"),
                    lx,
                    ly,
                    0.0,
                );
            }
            if state.boost_warmup > 0.01 {
                draw.color.a = state.boost_warmup;
                sprite(
                    draw,
                    &beam_region(
                        regions,
                        name,
                        "-beam-boost-center",
                        "drill-laser-boost-center",
                    ),
                    lx,
                    ly,
                    0.0,
                );
            }
            draw.scale = [1.0, 1.0];
        } else {
            let (sx, sy) = (
                (px as f32 - dx / 2.0) * TILE_SIZE,
                (py as f32 - dy / 2.0) * TILE_SIZE,
            );
            if state.boost_warmup < 0.99 {
                draw.color.a = 1.0 - state.boost_warmup;
                let edge = beam_region(regions, name, "-beam-end", "drill-laser-end");
                Drawf::laser_full(
                    draw,
                    &beam_region(regions, name, "-beam", "drill-laser"),
                    &edge,
                    &edge,
                    sx,
                    sy,
                    lx,
                    ly,
                    width,
                    lod,
                    false,
                    true,
                );
            }
            if state.boost_warmup > 0.001 {
                draw.color.a = state.boost_warmup;
                let edge = beam_region(regions, name, "-beam-boost-end", "drill-laser-boost-end");
                Drawf::laser_full(
                    draw,
                    &beam_region(regions, name, "-beam-boost", "drill-laser-boost"),
                    &edge,
                    &edge,
                    sx,
                    sy,
                    lx,
                    ly,
                    width,
                    lod,
                    false,
                    true,
                );
            }
            if state.warmup > 0.001 {
                Drawf::light_line(draw, sx, sy, lx, ly, 30.0, Color::ORANGE, 0.3 * state.warmup);
            }
        }
        draw.color = Color::WHITE;
        draw.mix = Color::CLEAR;
        if lod.l2 {
            draw.z = Layer::EFFECT;
            draw.stroke = state.warmup;
            random.set_state(index as i64, building.id as i64);
            let color = world.items[item as usize].color;
            let mut spark = beam.spark_color;
            spark.lerp(beam.boost_heat_color, state.boost_warmup);
            for _ in 0..beam.sparks {
                let fin = (world.time / beam.spark_life
                    + random.random_max(beam.spark_recurrence + 1.0))
                    % beam.spark_recurrence;
                let offset = random.range(2.0);
                let angle = building.rotation as f32 * 90.0 + random.range(beam.spark_spread);
                let distance = beam.spark_range * fin;
                let (vx, vy) = (
                    Mathf::cos_deg(angle) * distance,
                    Mathf::sin_deg(angle) * distance,
                );
                draw.color = spark;
                draw.color.lerp(color, fin);
                draw.color.a *= lod.alpha2;
                if fin <= 1.0 {
                    let angle = Mathf::atan2(vx, vy) * 180.0 / std::f32::consts::PI;
                    let length = Mathf::slope(fin) * beam.spark_size;
                    let start = [lx + vx + offset * ddx, ly + vy + offset * ddy];
                    draw.line(
                        start,
                        [
                            start[0] + Mathf::cos_deg(angle) * length,
                            start[1] + Mathf::sin_deg(angle) * length,
                        ],
                    );
                }
            }
            draw.reset();
        }
    }
    let glow = format!("{name}-glow");
    if regions.has_region(&glow) {
        draw.z = Layer::BLOCK_ADDITIVE;
        draw.blend = BlendMode::Additive;
        draw.color = beam.heat_color;
        draw.color.lerp(beam.boost_heat_color, state.boost_warmup);
        draw.color.a = state.warmup
            * (beam.heat_color.a
                * (1.0 - beam.heat_pulse
                    + Mathf::absin(world.time, beam.heat_pulse_scl, beam.heat_pulse)));
        sprite(
            draw,
            &regions.region(&glow),
            x,
            y,
            building.rotation as f32 * 90.0,
        );
        draw.blend = BlendMode::Normal;
        draw.color = Color::WHITE;
    }
    draw.blend = BlendMode::Normal;
    draw.reset();
}
fn beam_region(
    regions: &impl RegionSource,
    name: &str,
    suffix: &str,
    default_name: &str,
) -> crate::graphics::draw::TextureRegion {
    let name = format!("{name}{suffix}");
    regions.region(if regions.has_region(&name) {
        &name
    } else {
        default_name
    })
}
