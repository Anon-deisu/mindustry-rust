// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadVoid.java
use super::{
    PayloadRef, PayloadBlock, PayloadBlockState, PayloadDefinition, PayloadRuntime, PayloadState,
};
use crate::{
    arc::{graphics::Color, math::{Interp, Mathf, Vec2}},
    core::World,
    ctype::{ContentRef, ModOrigin},
    game::Team,
    graphics::{
        block_renderer::BlockRenderer,
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    world::{draw::sprite, Block, Building, TILE_SIZE},
};

/// The payload model owns the real carried Building/Unit. A draw transform
/// supplies PayloadBlockBuild.updatePayload's position without making a second
/// live entity or inserting a visual-only object into World.
#[derive(Clone, Copy, Debug)]
pub struct PayloadTransform {
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
}
pub trait PayloadDraw {
    fn draw_payload(
        &mut self,
        payload: &PayloadRef,
        transform: PayloadTransform,
        draw: &mut DrawList,
    );
    fn phase(&self) -> usize;
    fn yielded(&self) -> bool;
    fn resume_at(&mut self, next_phase: usize);
    fn set_payload(&mut self, payload: &PayloadRef, transform: PayloadTransform, draw: &mut DrawList);
    fn payload_transform(&self, payload: &PayloadRef) -> PayloadTransform;
    fn payload_icon(&mut self, payload: &PayloadRef) -> TextureRegion;
    fn overlay_icon(&self, name: &str) -> TextureRegion;
    fn draw_payload_shadow(
        &mut self,
        payload: &PayloadRef,
        transform: PayloadTransform,
        alpha: f32,
        draw: &mut DrawList,
    );
    fn generated_icons(&mut self, block: &ContentRef) -> Vec<TextureRegion>;
    fn unit_full_icon(&mut self, unit: &ContentRef) -> TextureRegion;
    fn animate_shields(&self) -> bool;
}

impl PayloadState {
    pub(crate) fn uses_payload_icon(&self) -> bool {
        // PayloadRouter inherits PayloadConveyorBuild.payloadDraw.
        matches!(self, Self::Conveyor(_) | Self::Router(_))
    }
}

impl PayloadRuntime {
    pub fn generated_icons(
        &self,
        block: &Block,
        regions: &impl RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let guard = self.definitions.get(&block.reference().object_id())?.borrow();
        let definition = &*guard;
        let region = regions.region(&block.name);
        Some(match definition {
            PayloadDefinition::Conveyor(_) | PayloadDefinition::Router(_) => {
                vec![regions.region(&format!("{}-icon", block.name))]
            }
            PayloadDefinition::Void(config) => {
                vec![region, factory_region(&config.payload, block, "-top", regions)]
            }
            PayloadDefinition::Constructor(config) => {
                producer_icons(&config.producer.payload, block, regions)
            }
            PayloadDefinition::SingleBlockProducer(config) => {
                producer_icons(&config.producer.payload, block, regions)
            }
            PayloadDefinition::Loader(config) => loader_icons(&config.payload, block, regions),
            PayloadDefinition::Unloader(config) => loader_icons(&config.loader.payload, block, regions),
            PayloadDefinition::Units(config) => config.generated_icons(block, regions),
            PayloadDefinition::Extra(config) => config.icons(block, regions),
            PayloadDefinition::Block(_) | PayloadDefinition::UnitBlock(_) => {
                let region = if block.variants == 0 {
                    region
                } else {
                    regions.region(&format!("{}1", block.name))
                };
                let mut icons = vec![region];
                let team = format!("{}-team", block.name);
                if regions.has_region(&team)
                    && !matches!(block.minfo.origin, Some(ModOrigin::Mod { .. }))
                {
                    icons.push(regions.region(&format!("{}-team-sharded", block.name)));
                }
                icons
            }
        })
    }
    pub fn draw(
        &self,
        world: &World,
        building: &Building,
        state: &mut PayloadState,
        units: &crate::entities::unit_world::UnitWorld,
        game: &crate::game::GameState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        payload_draw: &mut impl PayloadDraw,
        delta: f32,
    ) -> bool {
        let Some(handle) = self.definitions.get(&building.block.object_id()) else {
            return false;
        };
        let definition = handle.borrow();
        self.draw_state(
            world,
            building,
            &definition,
            state,
            units,
            game,
            regions,
            draw,
            payload_draw,
            delta,
        );
        true
    }
    /// Explicit state entry point also serves buildings inside another payload.
    pub fn draw_state(
        &self,
        world: &World,
        building: &Building,
        definition: &PayloadDefinition,
        state: &mut PayloadState,
        units: &crate::entities::unit_world::UnitWorld,
        game: &crate::game::GameState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        payload_draw: &mut impl PayloadDraw,
        delta: f32,
    ) {
        let block = world.resolve_block(&building.block);
        let (x, y, rotation) = (building.x, building.y, building.rotation as f32 * 90.0);
        let region = regions.region(&block.name);
        if payload_draw.phase() > 0 && matches!(&*state,
            PayloadState::Block(_) | PayloadState::UnitBlock(_)
                | PayloadState::Conveyor(_) | PayloadState::Router(_) | PayloadState::Void(_)) {
            return;
        }
        match (definition, state) {
            (PayloadDefinition::Extra(config), PayloadState::Extra(state)) => {
                config.draw(state, world, building, regions, draw, payload_draw, delta)
            }
            (PayloadDefinition::Units(config), PayloadState::Units(state)) => config.draw(
                state,
                world,
                building,
                units,
                game,
                regions,
                draw,
                payload_draw,
            ),
            (PayloadDefinition::UnitBlock(_), PayloadState::UnitBlock(state)) => {
                draw_base(building, block, regions, draw);
                state.payload.draw_team_top();
            }
            (PayloadDefinition::Block(_), PayloadState::Block(state)) => {
                draw_base(building, block, regions, draw);
                state.draw_team_top();
            }
            (PayloadDefinition::Conveyor(config), PayloadState::Conveyor(state)) => {
                draw_base(building, block, regions, draw);
                BlockRenderer::draw_team_top(building, block, regions, draw);
                let fraction = state.fract(config);
                draw.mix = Team::get(building.team as i32).color;
                draw.mix.a = ((0.8 - (fraction - 0.5).abs() * 2.0) / 0.8).max(0.0);
                let top = regions.region(&format!("{}-top", block.name));
                let size = block.size as f32 * TILE_SIZE;
                let next = conveyor_crop(&top, x, size, size * fraction);
                let previous = conveyor_crop(&top, x, size, size * (fraction - 1.0));
                slice(draw, &top, next, x, y, size, false, rotation);
                slice(draw, &top, previous, x, y, size, true, rotation);
                let blends = |direction| {
                    if direction == building.rotation {
                        !state.blocked || state.next.is_some()
                    } else {
                        blends(world, building, block, direction)
                    }
                };
                for direction in 0..4 {
                    if blends(direction) && direction != building.rotation {
                        draw.color.a = 1.0 - Interp::POW5_IN.apply(fraction);
                        slice(
                            draw,
                            &top,
                            previous,
                            x,
                            y,
                            size,
                            true,
                            (direction * 90 + 180) as f32,
                        );
                    }
                }
                draw.reset();
                let edge = regions.region(&format!("{}-edge", block.name));
                for direction in 0..4 {
                    if !blends(direction) {
                        sprite(draw, &edge, x, y, direction as f32 * 90.0);
                    }
                }
                draw.z = Layer::BLOCK_OVER;
                if let Some(payload) = &mut state.item {
                    payload_draw.resume_at(1);
                    draw_existing_payload(payload, draw, payload_draw);
                    return;
                }
            }
            (PayloadDefinition::Router(config), PayloadState::Router(state)) => {
                sprite(draw, &region, x, y, 0.0);
                let fraction = state.conveyor.fract(&config.conveyor);
                draw.mix = Team::get(building.team as i32).color;
                draw.mix.a = ((0.8 - (fraction - 0.5).abs() * 2.0) / 0.8).max(0.0);
                sprite(
                    draw,
                    &regions.region(&format!("{}-top", block.name)),
                    x,
                    y,
                    state.smooth_rot,
                );
                draw.reset();
                sprite(
                    draw,
                    &regions.region(&format!("{}-over", block.name)),
                    x,
                    y,
                    0.0,
                );
                draw.z = Layer::BLOCK_OVER;
                if let Some(payload) = &mut state.conveyor.item {
                    payload_draw.resume_at(1);
                    draw_existing_payload(payload, draw, payload_draw);
                    return;
                }
            }
            (PayloadDefinition::Void(config), PayloadState::Void(state)) => {
                sprite(draw, &region, x, y, 0.0);
                for direction in 0..4 {
                    if blends(world, building, block, direction) {
                        sprite(
                            draw,
                            &factory_region(&config.payload, block, "-in", regions),
                            x,
                            y,
                            (direction * 90 - 180) as f32,
                        );
                    }
                }
                sprite(
                    draw,
                    &factory_region(&config.payload, block, "-top", regions),
                    x,
                    y,
                    0.0,
                );
                draw.z = Layer::BLOCK_OVER;
                payload_draw.resume_at(1);
                draw_block_payload(building, state, draw, payload_draw);
            }
            (PayloadDefinition::Constructor(_), PayloadState::Producer(state))
            | (PayloadDefinition::SingleBlockProducer(_), PayloadState::Producer(state)) => {
                let (config, recipe) = match definition {
                    PayloadDefinition::Constructor(config) => {
                        (&config.producer.payload, state.recipe.as_ref())
                    }
                    PayloadDefinition::SingleBlockProducer(config) => {
                        (&config.producer.payload, Some(&config.result))
                    }
                    _ => unreachable!(),
                };
                if payload_draw.phase() == 0 {
                sprite(draw, &region, x, y, 0.0);
                sprite(
                    draw,
                    &factory_region(config, block, "-out", regions),
                    x,
                    y,
                    rotation,
                );
                if let Some(recipe_ref) = recipe {
                    let recipe = world.resolve_block(recipe_ref);
                    let progress = state.progress / recipe.build_time;
                    Drawf::shadow(draw, x, y, recipe.size as f32 * TILE_SIZE * 2.0, progress);
                    draw.z = Layer::BLOCK_BUILDING;
                    draw.color = Pal::ACCENT;
                    for icon in payload_draw.generated_icons(recipe_ref) {
                        draw.block_build(
                            &icon.name,
                            [x, y],
                            [icon.width * icon.scale, icon.height * icon.scale],
                            if recipe.rotate { rotation } else { 0.0 },
                            progress,
                            state.time,
                            1.0,
                        );
                    }
                    draw.color = Color::WHITE;
                    draw.z = Layer::BLOCK_BUILDING + 1.0;
                    draw.color = Pal::ACCENT;
                    draw.color.a = state.heat;
                    let line_x = x + Mathf::sin_scaled(
                        state.time,
                        10.0,
                        TILE_SIZE / 2.0 * recipe.size as f32 + 1.0,
                    );
                    let half = (recipe.size as f32 * TILE_SIZE + 1.0) / 2.0;
                    draw.line([line_x, y - half], [line_x, y + half]);
                    draw.reset();
                }
                payload_draw.resume_at(1);
                if draw_block_payload(building, &mut state.payload, draw, payload_draw) { return; }
                }
                draw.z = Layer::BLOCK_BUILDING + 1.1;
                sprite(draw, &factory_region(config, block, "-top", regions), x, y, 0.0);
            }
            (PayloadDefinition::Loader(config), PayloadState::Loader(state)) => draw_loader(
                world,
                building,
                &config.payload,
                &mut state.base,
                regions,
                draw,
                payload_draw,
            ),
            (PayloadDefinition::Unloader(config), PayloadState::Unloader(state)) => draw_loader(
                world,
                building,
                &config.loader.payload,
                &mut state.loader.base,
                regions,
                draw,
                payload_draw,
            ),
            _ => unreachable!("state matches payload definition"),
        }
    }
}
fn producer_icons(config: &PayloadBlock, block: &Block, regions: &impl RegionSource) -> Vec<TextureRegion> {
    vec![
        regions.region(&block.name),
        factory_region(config, block, "-out", regions),
        factory_region(config, block, "-top", regions),
    ]
}
fn loader_icons(config: &PayloadBlock, block: &Block, regions: &impl RegionSource) -> Vec<TextureRegion> {
    vec![
        regions.region(&block.name),
        factory_region(config, block, "-in", regions),
        factory_region(config, block, "-out", regions),
        factory_region(config, block, "-top", regions),
    ]
}
fn factory_region(
    config: &PayloadBlock,
    block: &Block,
    suffix: &str,
    regions: &impl RegionSource,
) -> TextureRegion {
    let mod_name = match &block.minfo.origin {
        Some(ModOrigin::Mod { name, .. }) => Some(name.as_str()),
        _ => None,
    };
    config.factory_region(block, suffix, mod_name, regions)
}
fn draw_base(building: &Building, block: &Block, regions: &impl RegionSource, draw: &mut DrawList) {
    let name = if block.variants == 0 {
        block.name.clone()
    } else {
        format!(
            "{}{}",
            block.name,
            Mathf::random_seed_int(building.tile as i64, 0, block.variants - 1) + 1
        )
    };
    sprite(
        draw,
        &regions.region(&name),
        building.x,
        building.y,
        if block.rotate && block.rotate_draw {
            building.rotation as f32 * 90.0
        } else {
            0.0
        },
    );
}
fn draw_existing_payload(
    payload: &PayloadRef,
    draw: &mut DrawList,
    renderer: &mut impl PayloadDraw,
) {
    let transform = renderer.payload_transform(payload);
    renderer.draw_payload(payload, transform, draw);
}
pub(crate) fn draw_block_payload(
    building: &Building,
    state: &mut PayloadBlockState,
    draw: &mut DrawList,
    renderer: &mut impl PayloadDraw,
) -> bool {
    if let Some(payload) = &state.payload {
        draw.z = Layer::BLOCK_OVER;
        renderer.draw_payload(
            payload,
            PayloadTransform {
                x: building.x + state.pay_vector.x,
                y: building.y + state.pay_vector.y,
                rotation: state.pay_rotation,
            },
            draw,
        );
    }
    renderer.yielded()
}
fn draw_loader(
    world: &World,
    building: &Building,
    config: &PayloadBlock,
    state: &mut PayloadBlockState,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    renderer: &mut impl PayloadDraw,
) {
    let block = world.resolve_block(&building.block);
    let (x, y, rotation) = (building.x, building.y, building.rotation as f32 * 90.0);
    if renderer.phase() == 0 {
    sprite(draw, &regions.region(&block.name), x, y, 0.0);
    let input = factory_region(config, block, "-in", regions);
    let mut connected = false;
    for direction in 0..4 {
        if blends(world, building, block, direction) && direction != building.rotation {
            sprite(draw, &input, x, y, (direction * 90 - 180) as f32);
            connected = true;
        }
    }
    if !connected {
        sprite(draw, &input, x, y, rotation);
    }
    sprite(
        draw,
        &factory_region(config, block, "-out", regions),
        x,
        y,
        rotation,
    );
    sprite(draw, &factory_region(config, block, "-top", regions), x, y, 0.0);
    draw.z = Layer::BLOCK_OVER;
    renderer.resume_at(1);
    if draw_block_payload(building, state, draw, renderer) { return; }
    }
    let over = format!("{}-over", block.name);
    if regions.has_region(&over) {
        draw.z = Layer::BLOCK_OVER + 0.1;
        sprite(draw, &regions.region(&over), x, y, 0.0);
    }
}
// PayloadConveyor.clipRegion translates the tile hitbox along X before rotation.
fn conveyor_crop(region: &TextureRegion, x: f32, size: f32, shift: f32) -> [f32; 4] {
    let left = x - size / 2.0;
    let sprite = left + shift;
    let start = left.max(sprite);
    let end = (left + size).min(sprite + size);
    if end <= start {
        return [0.0; 4];
    }
    [
        (start - sprite) / size * region.width,
        0.0,
        (end - start) / size * region.width,
        region.height,
    ]
}

fn slice(
    draw: &mut DrawList,
    region: &TextureRegion,
    crop: [f32; 4],
    x: f32,
    y: f32,
    size: f32,
    previous: bool,
    rotation: f32,
) {
    // TextureRegion.set keeps fractional UVs but rounds the drawn dimensions to pixels.
    let width = crop[2].round() * region.scale;
    let height = crop[3].round() * region.scale;
    let sign = if previous { -0.5 } else { 0.5 };
    let mut offset = Vec2::new((size - width) * sign, (size - height) * sign);
    offset.rotate(rotation);
    draw.sprite_slice(
        &region.name,
        crop,
        [x + offset.x, y + offset.y],
        [width, height],
        rotation,
    );
}
pub fn blends(world: &World, building: &Building, block: &Block, direction: i32) -> bool {
    let size = block.size;
    let stride = size / 2 + 1;
    let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][direction as usize];
    let Some(other) = world.build(
        building.tile_x() + dx * stride,
        building.tile_y() + dy * stride,
    ) else {
        return false;
    };
    let other_block = world.resolve_block(&other.block);
    if !other_block.outputs_payload {
        return false;
    }
    let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][other.rotation.rem_euclid(4) as usize];
    (other_block.size == size
        && (other.tile_x() - building.tile_x()).abs() % size == 0
        && (other.tile_y() - building.tile_y()).abs() % size == 0
        && ((other_block.rotate
            && other.tile_x() + dx * size == building.tile_x()
            && other.tile_y() + dy * size == building.tile_y())
            || !other_block.rotate
            || !other_block.output_facing))
        || (other_block.size != size
            && (if other.rotation % 2 == 0 {
                (other.y - building.y).abs()
            } else {
                (other.x - building.x).abs()
            }) <= ((size - other_block.size) as f32 * TILE_SIZE).abs() / 2.0
            && (!other_block.rotate
                || world
                    .nearby(other.tile, other.rotation)
                    .is_some_and(|front| front.id == building.id)
                || !other_block.output_facing))
}
